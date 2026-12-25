use std::path::Path;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::models::{
    AuthUser, ProjectRecord, SessionInfo, SyncStatus, TaskDto, TaskRecord, WorkspaceSnapshot,
    DEFAULT_SERVER_URL,
};

pub struct TaskUpdate<'a> {
    pub title: &'a str,
    pub status: &'a str,
    pub priority: &'a str,
    pub due_at: Option<String>,
    pub project_id: Option<String>,
    pub tags: &'a [String],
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
                ",
            )
            .map_err(|e| format!("SQLite init error: {e}"))?;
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
                .execute_batch("DELETE FROM projects; DELETE FROM tasks; DELETE FROM pending_ops;")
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
            .execute_batch("DELETE FROM projects; DELETE FROM tasks; DELETE FROM pending_ops;")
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

        // Collect affected tasks to enqueue detach ops cleanly
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                 FROM tasks WHERE project_id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let affected: Vec<TaskRecord> = stmt
            .query_map(params![id, user.id], |row| {
                Ok(TaskRecord {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    title: row.get(2)?,
                    status: row.get(3)?,
                    priority: row.get(4)?,
                    due_at: row.get(5)?,
                    project_id: row.get(6)?,
                    tags_json: row.get(7)?,
                    completed_at: row.get(8)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                    deleted_at: row.get(11)?,
                })
            })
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

    pub fn create_task_local(
        &self,
        title: &str,
        priority: &str,
        due_at: Option<String>,
        project_id: Option<String>,
        tags: &[String],
    ) -> Result<TaskRecord, String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err("Tiêu đề công việc không được để trống.".into());
        }
        let now = now_iso_utc();
        let task = TaskRecord {
            id: Uuid::new_v4().to_string(),
            user_id: user.id,
            title: trimmed.to_string(),
            status: "active".to_string(),
            priority: normalize_priority(priority).to_string(),
            due_at: due_at.filter(|s| !s.trim().is_empty()),
            project_id: project_id.filter(|s| !s.trim().is_empty()),
            tags_json: normalize_tags(tags),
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
        let existing: TaskRecord = self
            .conn
            .query_row(
                "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                 FROM tasks WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
                params![id, user.id],
                |row| {
                    Ok(TaskRecord {
                        id: row.get(0)?,
                        user_id: row.get(1)?,
                        title: row.get(2)?,
                        status: row.get(3)?,
                        priority: row.get(4)?,
                        due_at: row.get(5)?,
                        project_id: row.get(6)?,
                        tags_json: row.get(7)?,
                        completed_at: row.get(8)?,
                        created_at: row.get(9)?,
                        updated_at: row.get(10)?,
                        deleted_at: row.get(11)?,
                    })
                },
            )
            .map_err(|_| "Không tìm thấy công việc.".to_string())?;

        let now = now_iso_utc();
        let next_status = if patch.status == "complete" {
            "complete"
        } else {
            "active"
        };
        let completed_at = if next_status == "complete" {
            existing.completed_at.or_else(|| Some(now.clone()))
        } else {
            None
        };
        let trimmed = patch.title.trim();

        let updated = TaskRecord {
            title: if trimmed.is_empty() {
                existing.title
            } else {
                trimmed.to_string()
            },
            status: next_status.to_string(),
            priority: normalize_priority(patch.priority).to_string(),
            due_at: patch.due_at.filter(|s| !s.trim().is_empty()),
            project_id: patch.project_id.filter(|s| !s.trim().is_empty()),
            tags_json: normalize_tags(patch.tags),
            completed_at,
            updated_at: now,
            ..existing
        };

        self.upsert_task_lww(&updated)?;
        let json = serde_json::to_string(&updated).map_err(|e| e.to_string())?;
        self.queue_op("task", &updated.id, &json)?;
        Ok(updated)
    }

    pub fn delete_task_local(&self, id: &str) -> Result<(), String> {
        let user = self
            .get_user()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let existing: Option<TaskRecord> = self
            .conn
            .query_row(
                "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                 FROM tasks WHERE id = ?1 AND user_id = ?2",
                params![id, user.id],
                |row| {
                    Ok(TaskRecord {
                        id: row.get(0)?,
                        user_id: row.get(1)?,
                        title: row.get(2)?,
                        status: row.get(3)?,
                        priority: row.get(4)?,
                        due_at: row.get(5)?,
                        project_id: row.get(6)?,
                        tags_json: row.get(7)?,
                        completed_at: row.get(8)?,
                        created_at: row.get(9)?,
                        updated_at: row.get(10)?,
                        deleted_at: row.get(11)?,
                    })
                },
            )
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
                    id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   status = excluded.status,
                   priority = excluded.priority,
                   due_at = excluded.due_at,
                   project_id = excluded.project_id,
                   tags_json = excluded.tags_json,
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
                    task.completed_at,
                    task.created_at,
                    task.updated_at,
                    task.deleted_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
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

        let mut t_stmt = self
            .conn
            .prepare(
                "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                 FROM tasks
                 WHERE user_id = ?1 AND deleted_at IS NULL
                 ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let tasks: Vec<TaskDto> = t_stmt
            .query_map(params![user_id], |row| {
                Ok(TaskRecord {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    title: row.get(2)?,
                    status: row.get(3)?,
                    priority: row.get(4)?,
                    due_at: row.get(5)?,
                    project_id: row.get(6)?,
                    tags_json: row.get(7)?,
                    completed_at: row.get(8)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                    deleted_at: row.get(11)?,
                })
            })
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
        let task = db
            .create_task_local(
                "Viết Desktop App",
                "high",
                Some("2026-12-30T10:00:00.000Z".into()),
                Some(proj.id.clone()),
                &["rust".into(), "tauri".into()],
            )
            .unwrap();

        let updated = db
            .update_task_local(
                &task.id,
                TaskUpdate {
                    title: "Viết Desktop App v2",
                    status: "complete",
                    priority: "high",
                    due_at: None,
                    project_id: Some(proj.id.clone()),
                    tags: &["rust".into()],
                },
            )
            .unwrap();
        assert_eq!(updated.status, "complete");

        let batch = db.read_pending_batch().unwrap();
        assert_eq!(batch.projects.len(), 1);
        assert_eq!(batch.tasks.len(), 1);
        assert_eq!(batch.tasks[0].title, "Viết Desktop App v2");

        db.ack_pending_until(batch.max_seq).unwrap();
        let snap = db.get_snapshot().unwrap();
        assert_eq!(snap.sync_status.pending_count, 0);
        assert_eq!(snap.tasks.len(), 1);
        assert_eq!(snap.tasks[0].tags, vec!["rust"]);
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
