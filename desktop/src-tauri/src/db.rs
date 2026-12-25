use std::path::Path;

use chrono::{DateTime, Duration, Months, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::models::{
    AiSettings, AuthUser, ProjectRecord, SessionInfo, SubtaskItem, SyncStatus, TaskDto, TaskRecord,
    WorkspaceSnapshot, DEFAULT_SERVER_URL,
};

const TASK_COLS: &str = "id, user_id, title, status, priority, due_at, project_id, tags_json, notes, subtasks_json, recurrence, completed_at, created_at, updated_at, deleted_at";

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum TaskChange {
    Delete { id: String },
    Save { task: Box<TaskDto> },
}

pub struct TaskCreate<'a> {
    pub title: &'a str,
    pub priority: &'a str,
    pub due_at: Option<String>,
    pub project_id: Option<String>,
    pub tags: &'a [String],
    pub notes: &'a str,
    pub subtasks: &'a [SubtaskItem],
    pub recurrence: &'a str,
}

pub struct TaskUpdate<'a> {
    pub title: &'a str,
    pub status: &'a str,
    pub priority: &'a str,
    pub due_at: Option<String>,
    pub project_id: Option<String>,
    pub tags: &'a [String],
    pub notes: &'a str,
    pub subtasks: &'a [SubtaskItem],
    pub recurrence: &'a str,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueNotification {
    pub title: String,
    pub body: String,
}

pub fn now_iso_utc() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

pub fn normalize_tags(tags: &[String]) -> String {
    let mut clean: Vec<String> = Vec::new();
    for item in tags {
        for piece in item.split(',') {
            let trimmed = piece.trim().trim_start_matches('#').trim();
            if trimmed.is_empty() {
                continue;
            }
            let capped: String = trimmed.chars().take(24).collect();
            if !clean.iter().any(|t| t.eq_ignore_ascii_case(&capped)) {
                clean.push(capped);
                if clean.len() >= 8 {
                    break;
                }
            }
        }
        if clean.len() >= 8 {
            break;
        }
    }
    serde_json::to_string(&clean).unwrap_or_else(|_| "[]".to_string())
}

pub fn normalize_notes(raw: &str) -> String {
    raw.trim().chars().take(2000).collect()
}

pub fn normalize_subtasks(input: &[SubtaskItem]) -> String {
    let mut clean: Vec<SubtaskItem> = Vec::new();
    for item in input {
        let title: String = item.title.trim().chars().take(200).collect();
        if title.is_empty() {
            continue;
        }
        let id = if item.id.trim().is_empty() {
            Uuid::new_v4().to_string()
        } else {
            item.id.trim().chars().take(64).collect()
        };
        clean.push(SubtaskItem {
            id,
            title,
            done: item.done,
        });
        if clean.len() >= 20 {
            break;
        }
    }
    serde_json::to_string(&clean).unwrap_or_else(|_| "[]".to_string())
}

pub fn normalize_recurrence(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "daily" => "daily",
        "weekly" => "weekly",
        "monthly" => "monthly",
        _ => "none",
    }
}

pub fn next_occurrence_utc(
    current_due_at: Option<&str>,
    recurrence: &str,
    tz_offset_minutes: i32,
    now_utc: DateTime<Utc>,
) -> Option<String> {
    let rec = normalize_recurrence(recurrence);
    if rec == "none" {
        return None;
    }
    let anchor_utc = current_due_at
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(now_utc);

    let clamped = tz_offset_minutes.clamp(-840, 840) as i64;
    let offset_dur = Duration::minutes(clamped);
    let local_naive = (anchor_utc - offset_dur).naive_utc();

    let next_local = match rec {
        "daily" => local_naive + Duration::days(1),
        "weekly" => local_naive + Duration::days(7),
        "monthly" => {
            let next_date = local_naive
                .date()
                .checked_add_months(Months::new(1))
                .unwrap_or(local_naive.date() + Duration::days(30));
            next_date.and_time(local_naive.time())
        }
        _ => return None,
    };

    Some(
        Utc.from_utc_datetime(&(next_local + offset_dur))
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string(),
    )
}

pub fn normalize_priority(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "high" | "cao" => "high",
        "low" | "thap" | "thấp" => "low",
        _ => "medium",
    }
}

pub fn normalize_color(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        trimmed.to_ascii_lowercase()
    } else {
        "#8b5cf6".to_string()
    }
}

fn row_to_task_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskRecord> {
    Ok(TaskRecord {
        id: row.get(0)?,
        user_id: row.get(1)?,
        title: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        due_at: row.get(5)?,
        project_id: row.get(6)?,
        tags_json: row.get(7)?,
        notes: row.get(8)?,
        subtasks_json: row.get(9)?,
        recurrence: row.get(10)?,
        completed_at: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        deleted_at: row.get(14)?,
    })
}

fn mask_key(key: &str) -> String {
    let trimmed = key.trim();
    let count = trimmed.chars().count();
    if count <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = trimmed.chars().take(4).collect();
    let suffix: String = trimmed.chars().skip(count - 4).collect();
    format!("{prefix}••••{suffix}")
}

pub struct LocalDb {
    conn: Connection,
}

pub struct PendingBatch {
    pub max_seq: i64,
    pub projects: Vec<ProjectRecord>,
    pub tasks: Vec<TaskRecord>,
}

impl LocalDb {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Failed creating db dir: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Failed opening SQLite: {e}"))?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA foreign_keys = OFF;

                CREATE TABLE IF NOT EXISTS app_state (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS projects (
                    id TEXT PRIMARY KEY,
                    user_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    color TEXT NOT NULL DEFAULT '#8b5cf6',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    deleted_at TEXT
                );

                CREATE TABLE IF NOT EXISTS tasks (
                    id TEXT PRIMARY KEY,
                    user_id TEXT NOT NULL,
                    title TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'active',
                    priority TEXT NOT NULL DEFAULT 'medium',
                    due_at TEXT,
                    project_id TEXT,
                    tags_json TEXT NOT NULL DEFAULT '[]',
                    notes TEXT NOT NULL DEFAULT '',
                    subtasks_json TEXT NOT NULL DEFAULT '[]',
                    recurrence TEXT NOT NULL DEFAULT 'none',
                    completed_at TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    deleted_at TEXT
                );

                CREATE TABLE IF NOT EXISTS pending_ops (
                    seq INTEGER PRIMARY KEY AUTOINCREMENT,
                    entity TEXT NOT NULL,
                    entity_id TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    queued_at TEXT NOT NULL,
                    UNIQUE(entity, entity_id)
                );

                CREATE TABLE IF NOT EXISTS due_notifications (
                    task_id TEXT NOT NULL,
                    due_at TEXT NOT NULL,
                    stage TEXT NOT NULL,
                    notified_at TEXT NOT NULL,
                    PRIMARY KEY(task_id, due_at, stage)
                );
                ",
            )
            .map_err(|e| format!("SQLite init error: {e}"))?;

        // Idempotent column migrations for pre-existing local SQLite databases
        for alter in [
            "ALTER TABLE tasks ADD COLUMN notes TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE tasks ADD COLUMN subtasks_json TEXT NOT NULL DEFAULT '[]'",
            "ALTER TABLE tasks ADD COLUMN recurrence TEXT NOT NULL DEFAULT 'none'",
        ] {
            if let Err(err) = self.conn.execute(alter, []) {
                let msg = err.to_string();
                if !msg.contains("duplicate column name") {
                    return Err(format!("SQLite migration error: {msg}"));
                }
            }
        }
        Ok(())
    }

    fn get_state(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM app_state WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    fn set_state(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO app_state (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn delete_state(&self, key: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM app_state WHERE key = ?1", params![key])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_server_url(&self) -> Result<String, String> {
        let raw = self
            .get_state("server_url")?
            .unwrap_or_else(|| DEFAULT_SERVER_URL.to_string());
        Ok(raw.trim_end_matches('/').to_string())
    }

    pub fn set_server_url(&self, url: &str) -> Result<(), String> {
        let cleaned = url.trim().trim_end_matches('/');
        if cleaned.is_empty() {
            return Err("Server URL không được để trống.".into());
        }
        self.set_state("server_url", cleaned)
    }

    pub fn get_ai_settings(&self) -> Result<AiSettings, String> {
        let mode = match self.get_state("gemini_mode")?.as_deref() {
            Some("custom") => "custom".to_string(),
            _ => "system".to_string(),
        };
        let custom_key = self.get_state("custom_gemini_key")?.unwrap_or_default();
        let has_custom_key = !custom_key.trim().is_empty();
        let masked_key = if has_custom_key {
            mask_key(&custom_key)
        } else {
            String::new()
        };
        Ok(AiSettings {
            mode,
            has_custom_key,
            masked_key,
        })
    }

    pub fn set_ai_settings(
        &self,
        mode: &str,
        custom_key: Option<String>,
    ) -> Result<AiSettings, String> {
        if let Some(raw_key) = custom_key {
            let trimmed = raw_key.trim();
            if trimmed.is_empty() {
                self.delete_state("custom_gemini_key")?;
            } else {
                if trimmed.len() > 256 || trimmed.chars().any(char::is_whitespace) {
                    return Err("Gemini API Token không hợp lệ (không chứa khoảng trắng).".into());
                }
                self.set_state("custom_gemini_key", trimmed)?;
            }
        }
        let next_mode = if mode == "custom" { "custom" } else { "system" };
        self.set_state("gemini_mode", next_mode)?;
        self.get_ai_settings()
    }

    pub fn get_effective_custom_gemini_key(&self) -> Result<Option<String>, String> {
        if self.get_state("gemini_mode")?.as_deref() != Some("custom") {
            return Ok(None);
        }
        let key = self
            .get_state("custom_gemini_key")?
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
        if key.is_none() {
            return Err("Bạn đang chọn chế độ Key cá nhân nhưng chưa lưu Gemini API Token.".into());
        }
        Ok(key)
    }

    pub fn get_token(&self) -> Result<Option<String>, String> {
        self.get_state("token")
    }

    pub fn get_user(&self) -> Result<Option<AuthUser>, String> {
        match self.get_state("user_json")? {
            Some(raw) => serde_json::from_str::<AuthUser>(&raw)
                .map(Some)
                .map_err(|e| e.to_string()),
            None => Ok(None),
        }
    }

    pub fn get_session_info(&self) -> Result<SessionInfo, String> {
        Ok(SessionInfo {
            user: self.get_user()?,
            server_url: self.get_server_url()?,
        })
    }

    pub fn save_session(
        &self,
        token: &str,
        user: &AuthUser,
        server_url: &str,
    ) -> Result<(), String> {
        let prev_user = self.get_user()?;
        if prev_user.as_ref().map(|u| u.id.as_str()) != Some(user.id.as_str()) {
            self.conn
                .execute_batch(
                    "DELETE FROM projects; DELETE FROM tasks; DELETE FROM pending_ops; DELETE FROM due_notifications;",
                )
                .map_err(|e| e.to_string())?;
            self.delete_state("last_sync_at")?;
        }
        self.set_server_url(server_url)?;
        self.set_state("token", token)?;
        let user_json = serde_json::to_string(user).map_err(|e| e.to_string())?;
        self.set_state("user_json", &user_json)?;
        Ok(())
    }

    pub fn clear_session(&self) -> Result<(), String> {
        self.delete_state("token")?;
        self.delete_state("user_json")?;
        self.delete_state("last_sync_at")?;
        self.delete_state("last_error")?;
        self.conn
            .execute_batch(
                "DELETE FROM projects; DELETE FROM tasks; DELETE FROM pending_ops; DELETE FROM due_notifications;",
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_last_sync_at(&self) -> Result<Option<String>, String> {
        self.get_state("last_sync_at")
    }

    pub fn set_sync_meta(
        &self,
        is_online: bool,
        last_sync_at: Option<&str>,
        last_error: Option<&str>,
    ) -> Result<(), String> {
        self.set_state("is_online", if is_online { "1" } else { "0" })?;
        if let Some(ts) = last_sync_at {
            self.set_state("last_sync_at", ts)?;
        }
        match last_error {
            Some(err) => self.set_state("last_error", err)?,
            None => self.delete_state("last_error")?,
        }
        Ok(())
    }

    fn queue_op(&self, entity: &str, entity_id: &str, payload_json: &str) -> Result<(), String> {
        let now = now_iso_utc();
        self.conn
            .execute(
                "INSERT INTO pending_ops (entity, entity_id, payload_json, queued_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(entity, entity_id) DO UPDATE SET
                   payload_json = excluded.payload_json,
                   queued_at = excluded.queued_at,
                   seq = (SELECT COALESCE(MAX(seq), 0) + 1 FROM pending_ops)",
                params![entity, entity_id, payload_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn read_pending_batch(&self) -> Result<PendingBatch, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT seq, entity, payload_json FROM pending_ops ORDER BY seq ASC")
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        let mut max_seq = 0i64;
        let mut projects = Vec::new();
        let mut tasks = Vec::new();

        for row in rows {
            let (seq, entity, payload) = row.map_err(|e| e.to_string())?;
            if seq > max_seq {
                max_seq = seq;
            }
            if entity == "project" {
                if let Ok(p) = serde_json::from_str::<ProjectRecord>(&payload) {
                    projects.push(p);
                }
            } else if entity == "task" {
                if let Ok(t) = serde_json::from_str::<TaskRecord>(&payload) {
                    tasks.push(t);
                }
            }
        }

        Ok(PendingBatch {
            max_seq,
            projects,
            tasks,
        })
    }

    pub fn ack_pending_until(&self, max_seq: i64) -> Result<(), String> {
        if max_seq <= 0 {
            return Ok(());
        }
        self.conn
            .execute("DELETE FROM pending_ops WHERE seq <= ?1", params![max_seq])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_project_local(&self, name: &str, color: &str) -> Result<ProjectRecord, String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Tên danh mục không được để trống.".into());
        }
        let now = now_iso_utc();
        let project = ProjectRecord {
            id: Uuid::new_v4().to_string(),
            user_id: user.id,
            name: trimmed.to_string(),
            color: normalize_color(color),
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        };
        self.upsert_project_lww(&project)?;
        let json = serde_json::to_string(&project).map_err(|e| e.to_string())?;
        self.queue_op("project", &project.id, &json)?;
        Ok(project)
    }

    pub fn update_project_local(
        &self,
        id: &str,
        name: &str,
        color: &str,
    ) -> Result<ProjectRecord, String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let existing: ProjectRecord = self
            .conn
            .query_row(
                "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
                 FROM projects WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
                params![id, user.id],
                |row| {
                    Ok(ProjectRecord {
                        id: row.get(0)?,
                        user_id: row.get(1)?,
                        name: row.get(2)?,
                        color: row.get(3)?,
                        created_at: row.get(4)?,
                        updated_at: row.get(5)?,
                        deleted_at: row.get(6)?,
                    })
                },
            )
            .map_err(|_| "Không tìm thấy danh mục.".to_string())?;

        let trimmed = name.trim();
        let updated = ProjectRecord {
            name: if trimmed.is_empty() {
                existing.name
            } else {
                trimmed.to_string()
            },
            color: normalize_color(color),
            updated_at: now_iso_utc(),
            ..existing
        };
        self.upsert_project_lww(&updated)?;
        let json = serde_json::to_string(&updated).map_err(|e| e.to_string())?;
        self.queue_op("project", &updated.id, &json)?;
        Ok(updated)
    }

    pub fn delete_project_local(&self, id: &str) -> Result<(), String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let now = now_iso_utc();

        let sql = format!(
            "SELECT {TASK_COLS} FROM tasks WHERE project_id = ?1 AND user_id = ?2 AND deleted_at IS NULL"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let affected: Vec<TaskRecord> = stmt
            .query_map(params![id, user.id], row_to_task_record)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        for mut task in affected {
            task.project_id = None;
            task.updated_at = now.clone();
            self.upsert_task_lww(&task)?;
            let json = serde_json::to_string(&task).map_err(|e| e.to_string())?;
            self.queue_op("task", &task.id, &json)?;
        }

        let existing: Option<ProjectRecord> = self
            .conn
            .query_row(
                "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
                 FROM projects WHERE id = ?1 AND user_id = ?2",
                params![id, user.id],
                |row| {
                    Ok(ProjectRecord {
                        id: row.get(0)?,
                        user_id: row.get(1)?,
                        name: row.get(2)?,
                        color: row.get(3)?,
                        created_at: row.get(4)?,
                        updated_at: row.get(5)?,
                        deleted_at: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        if let Some(mut proj) = existing {
            proj.deleted_at = Some(now.clone());
            proj.updated_at = now;
            self.upsert_project_lww(&proj)?;
            let json = serde_json::to_string(&proj).map_err(|e| e.to_string())?;
            self.queue_op("project", &proj.id, &json)?;
        }
        Ok(())
    }

    pub fn create_task_local(&self, input: TaskCreate<'_>) -> Result<TaskRecord, String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let trimmed = input.title.trim();
        if trimmed.is_empty() {
            return Err("Tiêu đề công việc không được để trống.".into());
        }
        let now = now_iso_utc();
        let task = TaskRecord {
            id: Uuid::new_v4().to_string(),
            user_id: user.id,
            title: trimmed.to_string(),
            status: "active".to_string(),
            priority: normalize_priority(input.priority).to_string(),
            due_at: input.due_at.filter(|s| !s.trim().is_empty()),
            project_id: input.project_id.filter(|s| !s.trim().is_empty()),
            tags_json: normalize_tags(input.tags),
            notes: normalize_notes(input.notes),
            subtasks_json: normalize_subtasks(input.subtasks),
            recurrence: normalize_recurrence(input.recurrence).to_string(),
            completed_at: None,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        };
        self.upsert_task_lww(&task)?;
        let json = serde_json::to_string(&task).map_err(|e| e.to_string())?;
        self.queue_op("task", &task.id, &json)?;
        Ok(task)
    }

    pub fn update_task_local(&self, id: &str, patch: TaskUpdate<'_>) -> Result<TaskRecord, String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let sql = format!(
            "SELECT {TASK_COLS} FROM tasks WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL"
        );
        let existing: TaskRecord = self
            .conn
            .query_row(&sql, params![id, user.id], row_to_task_record)
            .map_err(|_| "Không tìm thấy công việc.".to_string())?;

        let now = now_iso_utc();
        let next_status = if patch.status == "complete" {
            "complete"
        } else {
            "active"
        };
        let completed_at = if next_status == "complete" {
            existing.completed_at.clone().or_else(|| Some(now.clone()))
        } else {
            None
        };
        let trimmed = patch.title.trim();
        let recurrence = normalize_recurrence(patch.recurrence).to_string();

        let updated = TaskRecord {
            title: if trimmed.is_empty() {
                existing.title.clone()
            } else {
                trimmed.to_string()
            },
            status: next_status.to_string(),
            priority: normalize_priority(patch.priority).to_string(),
            due_at: patch.due_at.filter(|s| !s.trim().is_empty()),
            project_id: patch.project_id.filter(|s| !s.trim().is_empty()),
            tags_json: normalize_tags(patch.tags),
            notes: normalize_notes(patch.notes),
            subtasks_json: normalize_subtasks(patch.subtasks),
            recurrence: recurrence.clone(),
            completed_at,
            updated_at: now.clone(),
            ..existing.clone()
        };

        self.upsert_task_lww(&updated)?;
        let json = serde_json::to_string(&updated).map_err(|e| e.to_string())?;
        self.queue_op("task", &updated.id, &json)?;

        if existing.status == "active" && updated.status == "complete" && recurrence != "none" {
            let next_due = next_occurrence_utc(
                updated.due_at.as_deref(),
                &recurrence,
                patch.tz_offset_minutes,
                Utc::now(),
            );
            let reset_subs: Vec<SubtaskItem> =
                serde_json::from_str::<Vec<SubtaskItem>>(&updated.subtasks_json)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|mut s| {
                        s.id = Uuid::new_v4().to_string();
                        s.done = false;
                        s
                    })
                    .collect();
            let next_task = TaskRecord {
                id: Uuid::new_v4().to_string(),
                user_id: user.id,
                title: updated.title.clone(),
                status: "active".to_string(),
                priority: updated.priority.clone(),
                due_at: next_due,
                project_id: updated.project_id.clone(),
                tags_json: updated.tags_json.clone(),
                notes: updated.notes.clone(),
                subtasks_json: serde_json::to_string(&reset_subs)
                    .unwrap_or_else(|_| "[]".to_string()),
                recurrence,
                completed_at: None,
                created_at: now.clone(),
                updated_at: now,
                deleted_at: None,
            };
            self.upsert_task_lww(&next_task)?;
            let next_json = serde_json::to_string(&next_task).map_err(|e| e.to_string())?;
            self.queue_op("task", &next_task.id, &next_json)?;
        }

        Ok(updated)
    }

    pub fn toggle_subtask_local(
        &self,
        task_id: &str,
        subtask_id: &str,
    ) -> Result<TaskRecord, String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let sql = format!(
            "SELECT {TASK_COLS} FROM tasks WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL"
        );
        let existing: TaskRecord = self
            .conn
            .query_row(&sql, params![task_id, user.id], row_to_task_record)
            .map_err(|_| "Không tìm thấy công việc.".to_string())?;

        let mut items =
            serde_json::from_str::<Vec<SubtaskItem>>(&existing.subtasks_json).unwrap_or_default();
        if let Some(target) = items.iter_mut().find(|s| s.id == subtask_id) {
            target.done = !target.done;
        }
        let updated = TaskRecord {
            subtasks_json: normalize_subtasks(&items),
            updated_at: now_iso_utc(),
            ..existing
        };
        self.upsert_task_lww(&updated)?;
        let json = serde_json::to_string(&updated).map_err(|e| e.to_string())?;
        self.queue_op("task", &updated.id, &json)?;
        Ok(updated)
    }

    pub fn restore_task_local(&self, id: &str) -> Result<(), String> {
        let user = self.get_user()?.ok_or("Chưa đăng nhập.")?;
        let sql=format!("SELECT {TASK_COLS} FROM tasks WHERE user_id=?1 AND id=?2 AND julianday(deleted_at)>julianday('now','-30 days')");
        let mut record = self
            .conn
            .query_row(&sql, params![user.id, id], row_to_task_record)
            .map_err(|_| "Việc đã hết hạn khôi phục.")?;
        record.deleted_at = None;
        record.updated_at = now_iso_utc();
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| e.to_string())?;
        self.upsert_task_lww(&record)?;
        self.queue_op(
            "task",
            id,
            &serde_json::to_string(&record).map_err(|e| e.to_string())?,
        )?;
        tx.commit().map_err(|e| e.to_string())
    }
    pub fn change_tasks(
        &self,
        changes: Vec<TaskChange>,
        tz_offset_minutes: i32,
    ) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| e.to_string())?;
        for change in changes {
            match change {
                TaskChange::Delete { id } => self.delete_task_local(&id)?,
                TaskChange::Save { task } => {
                    let current = tx
                        .query_row(
                            "SELECT updated_at FROM tasks WHERE id=?1 AND deleted_at IS NULL",
                            params![task.id],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(|e| e.to_string())?;
                    if current.as_ref() != Some(&task.updated_at) {
                        return Err(format!(
                            "Công việc đã thay đổi. Hãy chọn lại {}.",
                            task.title
                        ));
                    }
                    self.update_task_local(
                        &task.id,
                        TaskUpdate {
                            title: &task.title,
                            status: &task.status,
                            priority: &task.priority,
                            due_at: task.due_at,
                            project_id: task.project_id,
                            tags: &task.tags,
                            notes: &task.notes,
                            subtasks: &task.subtasks,
                            recurrence: &task.recurrence,
                            tz_offset_minutes,
                        },
                    )?;
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn delete_task_local(&self, id: &str) -> Result<(), String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let sql = format!("SELECT {TASK_COLS} FROM tasks WHERE id = ?1 AND user_id = ?2");
        let existing: Option<TaskRecord> = self
            .conn
            .query_row(&sql, params![id, user.id], row_to_task_record)
            .optional()
            .map_err(|e| e.to_string())?;

        if let Some(mut task) = existing {
            let now = now_iso_utc();
            task.deleted_at = Some(now.clone());
            task.updated_at = now;
            self.upsert_task_lww(&task)?;
            let json = serde_json::to_string(&task).map_err(|e| e.to_string())?;
            self.queue_op("task", &task.id, &json)?;
        }
        Ok(())
    }

    pub fn upsert_project_lww(&self, project: &ProjectRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO projects (id, user_id, name, color, created_at, updated_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   color = excluded.color,
                   updated_at = excluded.updated_at,
                   deleted_at = excluded.deleted_at
                 WHERE excluded.updated_at >= projects.updated_at",
                params![
                    project.id,
                    project.user_id,
                    project.name,
                    project.color,
                    project.created_at,
                    project.updated_at,
                    project.deleted_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_task_lww(&self, task: &TaskRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO tasks (
                    id, user_id, title, status, priority, due_at, project_id, tags_json, notes, subtasks_json, recurrence, completed_at, created_at, updated_at, deleted_at
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   status = excluded.status,
                   priority = excluded.priority,
                   due_at = excluded.due_at,
                   project_id = excluded.project_id,
                   tags_json = excluded.tags_json,
                   notes = excluded.notes,
                   subtasks_json = excluded.subtasks_json,
                   recurrence = excluded.recurrence,
                   completed_at = excluded.completed_at,
                   updated_at = excluded.updated_at,
                   deleted_at = excluded.deleted_at
                 WHERE excluded.updated_at >= tasks.updated_at",
                params![
                    task.id,
                    task.user_id,
                    task.title,
                    task.status,
                    task.priority,
                    task.due_at,
                    task.project_id,
                    task.tags_json,
                    task.notes,
                    task.subtasks_json,
                    task.recurrence,
                    task.completed_at,
                    task.created_at,
                    task.updated_at,
                    task.deleted_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn collect_due_notifications(
        &self,
        now_utc: DateTime<Utc>,
    ) -> Result<Vec<DueNotification>, String> {
        let Some(user) = self.get_user()? else {
            return Ok(Vec::new());
        };
        let sql = format!(
            "SELECT {TASK_COLS} FROM tasks
             WHERE user_id = ?1 AND deleted_at IS NULL AND status = 'active' AND due_at IS NOT NULL"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let active_tasks: Vec<TaskRecord> = stmt
            .query_map(params![user.id], row_to_task_record)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let now_str = now_utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
        let mut out = Vec::new();
        for task in active_tasks {
            let Some(ref due_str) = task.due_at else {
                continue;
            };
            let Ok(due_dt) = DateTime::parse_from_rfc3339(due_str) else {
                continue;
            };
            let rem_secs = (due_dt.with_timezone(&Utc) - now_utc).num_seconds();
            let (stage, notif_title, notif_body) = if rem_secs > 0 && rem_secs <= 1800 {
                let mins = (rem_secs + 59) / 60;
                (
                    "soon",
                    "TodoApp • Sắp đến hạn công việc".to_string(),
                    format!("{} (còn khoảng {} phút)", task.title, mins),
                )
            } else if (-3600..=0).contains(&rem_secs) {
                (
                    "due",
                    "TodoApp • Đã đến hạn công việc!".to_string(),
                    task.title.clone(),
                )
            } else {
                continue;
            };

            let inserted = self
                .conn
                .execute(
                    "INSERT OR IGNORE INTO due_notifications (task_id, due_at, stage, notified_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![task.id, due_str, stage, now_str],
                )
                .map_err(|e| e.to_string())?;
            if inserted > 0 {
                out.push(DueNotification {
                    title: notif_title,
                    body: notif_body,
                });
            }
        }
        Ok(out)
    }

    pub fn get_snapshot(&self) -> Result<WorkspaceSnapshot, String> {
        let user_id = self.get_user()?.map(|u| u.id).unwrap_or_default();

        let mut p_stmt = self
            .conn
            .prepare(
                "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
                 FROM projects
                 WHERE user_id = ?1 AND deleted_at IS NULL
                 ORDER BY created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let projects = p_stmt
            .query_map(params![user_id], |row| {
                Ok(ProjectRecord {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    name: row.get(2)?,
                    color: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                    deleted_at: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let sql = format!(
            "SELECT {TASK_COLS}
             FROM tasks
             WHERE user_id = ?1 AND (deleted_at IS NULL OR julianday(deleted_at)>julianday('now','-30 days'))
             ORDER BY created_at DESC"
        );
        let mut t_stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let tasks: Vec<TaskDto> = t_stmt
            .query_map(params![user_id], row_to_task_record)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(TaskDto::from)
            .collect();

        let pending_count: usize = self
            .conn
            .query_row("SELECT COUNT(*) FROM pending_ops", [], |row| row.get(0))
            .unwrap_or(0);
        let is_online = self.get_state("is_online")?.as_deref() != Some("0");
        let last_sync_at = self.get_last_sync_at()?;
        let last_error = self.get_state("last_error")?;

        Ok(WorkspaceSnapshot {
            projects,
            tasks,
            sync_status: SyncStatus {
                pending_count,
                last_sync_at,
                is_online,
                last_error,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_user(db: &LocalDb) {
        db.save_session(
            "tok.sig",
            &AuthUser {
                id: "u1".into(),
                username: "Quan".into(),
                email: "quan@example.com".into(),
            },
            DEFAULT_SERVER_URL,
        )
        .unwrap();
    }

    #[test]
    fn offline_crud_queues_pending_ops_and_dedups() {
        let db = LocalDb::open_in_memory().unwrap();
        seed_user(&db);

        let proj = db.create_project_local("Học tập", "#8b5cf6").unwrap();
        let sub = SubtaskItem {
            id: "s1".into(),
            title: "Bước 1".into(),
            done: false,
        };
        let task = db
            .create_task_local(TaskCreate {
                title: "Viết Desktop App",
                priority: "high",
                due_at: Some("2026-12-30T10:00:00.000Z".into()),
                project_id: Some(proj.id.clone()),
                tags: &["rust".into(), "tauri".into()],
                notes: "Ghi chú chi tiết",
                subtasks: std::slice::from_ref(&sub),
                recurrence: "weekly",
            })
            .unwrap();

        let updated = db
            .update_task_local(
                &task.id,
                TaskUpdate {
                    title: "Viết Desktop App v2",
                    status: "complete",
                    priority: "high",
                    due_at: task.due_at.clone(),
                    project_id: Some(proj.id.clone()),
                    tags: &["rust".into()],
                    notes: "Đã xong bước 1",
                    subtasks: &[SubtaskItem { done: true, ..sub }],
                    recurrence: "weekly",
                    tz_offset_minutes: -420,
                },
            )
            .unwrap();
        assert_eq!(updated.status, "complete");

        let batch = db.read_pending_batch().unwrap();
        assert_eq!(batch.projects.len(), 1);
        // Completed task + auto-spawned next weekly occurrence
        assert_eq!(batch.tasks.len(), 2);

        db.ack_pending_until(batch.max_seq).unwrap();
        let snap = db.get_snapshot().unwrap();
        assert_eq!(snap.sync_status.pending_count, 0);
        assert_eq!(snap.tasks.len(), 2);
        let active = snap.tasks.iter().find(|t| t.status == "active").unwrap();
        assert_eq!(active.due_at.as_deref(), Some("2027-01-06T10:00:00.000Z"));
        assert!(!active.subtasks[0].done);
        db.delete_task_local(&task.id).unwrap();
        assert!(db
            .get_snapshot()
            .unwrap()
            .tasks
            .iter()
            .any(|t| t.deleted_at.is_some()));
        db.restore_task_local(&task.id).unwrap();
        let pending = db.read_pending_batch().unwrap();
        assert_eq!(pending.tasks.len(), 1);
        assert!(pending.tasks[0].deleted_at.is_none());
        db.conn
            .execute("UPDATE tasks SET deleted_at='2000-01-01'", [])
            .unwrap();
        assert!(db.restore_task_local(&task.id).is_err());
    }

    #[test]
    fn due_notifications_fire_once_per_stage() {
        let db = LocalDb::open_in_memory().unwrap();
        seed_user(&db);
        let now = Utc.with_ymd_and_hms(2026, 12, 26, 10, 0, 0).unwrap();
        let soon_due = (now + Duration::minutes(15))
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string();

        db.create_task_local(TaskCreate {
            title: "Nộp báo cáo",
            priority: "high",
            due_at: Some(soon_due),
            project_id: None,
            tags: &[],
            notes: "",
            subtasks: &[],
            recurrence: "none",
        })
        .unwrap();

        let first = db.collect_due_notifications(now).unwrap();
        assert_eq!(first.len(), 1);
        let second = db.collect_due_notifications(now).unwrap();
        assert!(second.is_empty());
    }

    #[test]
    fn lww_ignores_older_server_records() {
        let db = LocalDb::open_in_memory().unwrap();
        seed_user(&db);

        let newer = TaskRecord {
            id: "t1".into(),
            user_id: "u1".into(),
            title: "Bản mới nhất".into(),
            status: "active".into(),
            priority: "high".into(),
            due_at: None,
            project_id: None,
            tags_json: "[]".into(),
            notes: String::new(),
            subtasks_json: "[]".into(),
            recurrence: "none".into(),
            completed_at: None,
            created_at: "2026-12-25T10:00:00.000Z".into(),
            updated_at: "2026-12-25T12:00:00.000Z".into(),
            deleted_at: None,
        };
        db.upsert_task_lww(&newer).unwrap();

        let stale = TaskRecord {
            title: "Bản cũ từ server".into(),
            updated_at: "2026-12-25T11:00:00.000Z".into(),
            ..newer
        };
        db.upsert_task_lww(&stale).unwrap();

        let snap = db.get_snapshot().unwrap();
        assert_eq!(snap.tasks[0].title, "Bản mới nhất");
    }
}
