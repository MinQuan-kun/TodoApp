use chrono::{DateTime, Utc};
use serde::Deserialize;
use worker::{wasm_bindgen::JsValue, D1Database, Result};

use crate::db::models::{
    date_filter_start_iso, format_iso_utc, normalize_tags_list, DateFilter, Priority, SortMode,
    TaskFilter, TaskRow, PAGE_LIMIT,
};

#[derive(Debug, Clone, Default)]
pub struct TaskQueryFilters<'a> {
    pub date_filter: Option<DateFilter>,
    pub task_filter: Option<TaskFilter>,
    pub priority: Option<Priority>,
    pub project_id: Option<&'a str>,
    pub tag: Option<&'a str>,
    pub search: Option<&'a str>,
    pub sort: Option<SortMode>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceQueryResult {
    pub tasks: Vec<TaskRow>,
    pub active_count: usize,
    pub complete_count: usize,
    pub overdue_count: usize,
    pub page: usize,
    pub total_pages: usize,
    pub all_tags: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct NewTaskInput<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub title: &'a str,
    pub priority: Priority,
    pub due_at: Option<&'a str>,
    pub project_id: Option<&'a str>,
    pub tags_json: &'a str,
    pub now_iso: &'a str,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateTaskInput<'a> {
    pub new_title: Option<&'a str>,
    pub new_status: Option<&'a str>,
    pub new_priority: Option<Priority>,
    pub update_due_at: bool,
    pub new_due_at: Option<&'a str>,
    pub update_project_id: bool,
    pub new_project_id: Option<&'a str>,
    pub new_tags_json: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
struct TaskCountsRow {
    active_count: usize,
    complete_count: usize,
    overdue_count: usize,
}

#[derive(Debug, Deserialize)]
struct TagsOnlyRow {
    tags_json: String,
}

pub async fn query_workspace_tasks(
    db: &D1Database,
    user_id: &str,
    filters: &TaskQueryFilters<'_>,
    requested_page: usize,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> Result<WorkspaceQueryResult> {
    let date_filter = filters.date_filter.unwrap_or(DateFilter::Today);
    let task_filter = filters.task_filter.unwrap_or(TaskFilter::All);
    let sort_mode = filters.sort.unwrap_or(SortMode::Newest);
    let now_iso = format_iso_utc(now_utc);

    let start_iso = date_filter_start_iso(date_filter, now_utc, tz_offset_minutes);
    let start_js = start_iso
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let due_mode_js = match date_filter {
        DateFilter::Overdue => JsValue::from_str("overdue"),
        DateFilter::Upcoming => JsValue::from_str("upcoming"),
        _ => JsValue::NULL,
    };

    let priority_js = filters
        .priority
        .map(|p| JsValue::from_str(p.as_str()))
        .unwrap_or(JsValue::NULL);
    let project_js = filters
        .project_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let tag_pattern_js = filters
        .tag
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|t| JsValue::from_str(&format!("%\"{}\"%", t)))
        .unwrap_or(JsValue::NULL);
    let search_pattern_js = filters
        .search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|q| JsValue::from_str(&format!("%{q}%")))
        .unwrap_or(JsValue::NULL);

    let count_stmt = db
        .prepare(
            "SELECT
                COALESCE(SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END), 0) AS active_count,
                COALESCE(SUM(CASE WHEN status = 'complete' THEN 1 ELSE 0 END), 0) AS complete_count,
                COALESCE(SUM(CASE WHEN status = 'active' AND due_at IS NOT NULL AND due_at < ?10 THEN 1 ELSE 0 END), 0) AS overdue_count
             FROM tasks
             WHERE user_id = ?1
               AND deleted_at IS NULL
               AND (?2 IS NULL OR created_at >= ?2)
               AND (?3 IS NULL
                    OR (?3 = 'overdue' AND status = 'active' AND due_at IS NOT NULL AND due_at < ?10)
                    OR (?3 = 'upcoming' AND status = 'active' AND due_at IS NOT NULL AND due_at >= ?10))
               AND (?4 IS NULL OR priority = ?4)
               AND (?5 IS NULL OR project_id = ?5)
               AND (?6 IS NULL OR lower(tags_json) LIKE lower(?6))
               AND (?7 IS NULL OR lower(title) LIKE lower(?7))",
        )
        .bind(&[
            JsValue::from_str(user_id),
            start_js.clone(),
            due_mode_js.clone(),
            priority_js.clone(),
            project_js.clone(),
            tag_pattern_js.clone(),
            search_pattern_js.clone(),
            JsValue::NULL,
            JsValue::NULL,
            JsValue::from_str(&now_iso),
        ])?;

    let counts = count_stmt
        .first::<TaskCountsRow>(None)
        .await?
        .unwrap_or(TaskCountsRow {
            active_count: 0,
            complete_count: 0,
            overdue_count: 0,
        });

    let filtered_total = match task_filter {
        TaskFilter::All => counts.active_count + counts.complete_count,
        TaskFilter::Active => counts.active_count,
        TaskFilter::Completed => counts.complete_count,
    };

    let total_pages = filtered_total.div_ceil(PAGE_LIMIT).max(1);
    let page = requested_page.clamp(1, total_pages);
    let offset = (page - 1) * PAGE_LIMIT;

    let status_js = match task_filter {
        TaskFilter::All => JsValue::NULL,
        TaskFilter::Active => JsValue::from_str("active"),
        TaskFilter::Completed => JsValue::from_str("complete"),
    };

    let order_clause = match sort_mode {
        SortMode::Due => {
            "ORDER BY CASE WHEN due_at IS NULL THEN 1 ELSE 0 END ASC, due_at ASC, created_at DESC"
        }
        SortMode::Priority => {
            "ORDER BY CASE priority WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END ASC, created_at DESC"
        }
        SortMode::Newest => "ORDER BY created_at DESC",
    };

    let sql = format!(
        "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
         FROM tasks
         WHERE user_id = ?1
           AND deleted_at IS NULL
           AND (?2 IS NULL OR created_at >= ?2)
           AND (?3 IS NULL
                OR (?3 = 'overdue' AND status = 'active' AND due_at IS NOT NULL AND due_at < ?10)
                OR (?3 = 'upcoming' AND status = 'active' AND due_at IS NOT NULL AND due_at >= ?10))
           AND (?4 IS NULL OR priority = ?4)
           AND (?5 IS NULL OR project_id = ?5)
           AND (?6 IS NULL OR lower(tags_json) LIKE lower(?6))
           AND (?7 IS NULL OR lower(title) LIKE lower(?7))
           AND (?8 IS NULL OR status = ?8)
         {order_clause}
         LIMIT ?9 OFFSET ?11"
    );

    let list_stmt = db.prepare(sql).bind(&[
        JsValue::from_str(user_id),
        start_js,
        due_mode_js,
        priority_js,
        project_js,
        tag_pattern_js,
        search_pattern_js,
        status_js,
        JsValue::from_f64(PAGE_LIMIT as f64),
        JsValue::from_str(&now_iso),
        JsValue::from_f64(offset as f64),
    ])?;

    let tasks = list_stmt.all().await?.results::<TaskRow>()?;
    let all_tags = list_user_tags(db, user_id).await.unwrap_or_default();

    Ok(WorkspaceQueryResult {
        tasks,
        active_count: counts.active_count,
        complete_count: counts.complete_count,
        overdue_count: counts.overdue_count,
        page,
        total_pages: if filtered_total == 0 { 0 } else { total_pages },
        all_tags,
    })
}

pub async fn list_user_tags(db: &D1Database, user_id: &str) -> Result<Vec<String>> {
    let stmt = db
        .prepare("SELECT tags_json FROM tasks WHERE user_id = ?1 AND deleted_at IS NULL AND tags_json != '[]'")
        .bind(&[JsValue::from_str(user_id)])?;
    let rows = stmt.all().await?.results::<TagsOnlyRow>()?;
    let mut collected = Vec::new();
    for row in rows {
        if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&row.tags_json) {
            collected.extend(parsed);
        }
    }
    let (deduped, _) = normalize_tags_list(&collected);
    Ok(deduped)
}

pub async fn list_tasks_filtered_api(
    db: &D1Database,
    user_id: &str,
    filters: &TaskQueryFilters<'_>,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> Result<Vec<TaskRow>> {
    let date_filter = filters.date_filter.unwrap_or(DateFilter::All);
    let task_filter = filters.task_filter.unwrap_or(TaskFilter::All);
    let sort_mode = filters.sort.unwrap_or(SortMode::Newest);
    let now_iso = format_iso_utc(now_utc);

    let start_iso = date_filter_start_iso(date_filter, now_utc, tz_offset_minutes);
    let start_js = start_iso
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let due_mode_js = match date_filter {
        DateFilter::Overdue => JsValue::from_str("overdue"),
        DateFilter::Upcoming => JsValue::from_str("upcoming"),
        _ => JsValue::NULL,
    };
    let priority_js = filters
        .priority
        .map(|p| JsValue::from_str(p.as_str()))
        .unwrap_or(JsValue::NULL);
    let project_js = filters
        .project_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let tag_pattern_js = filters
        .tag
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|t| JsValue::from_str(&format!("%\"{}\"%", t)))
        .unwrap_or(JsValue::NULL);
    let search_pattern_js = filters
        .search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|q| JsValue::from_str(&format!("%{q}%")))
        .unwrap_or(JsValue::NULL);
    let status_js = match task_filter {
        TaskFilter::All => JsValue::NULL,
        TaskFilter::Active => JsValue::from_str("active"),
        TaskFilter::Completed => JsValue::from_str("complete"),
    };

    let order_clause = match sort_mode {
        SortMode::Due => {
            "ORDER BY CASE WHEN due_at IS NULL THEN 1 ELSE 0 END ASC, due_at ASC, created_at DESC"
        }
        SortMode::Priority => {
            "ORDER BY CASE priority WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END ASC, created_at DESC"
        }
        SortMode::Newest => "ORDER BY created_at DESC",
    };

    let sql = format!(
        "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
         FROM tasks
         WHERE user_id = ?1
           AND deleted_at IS NULL
           AND (?2 IS NULL OR created_at >= ?2)
           AND (?3 IS NULL
                OR (?3 = 'overdue' AND status = 'active' AND due_at IS NOT NULL AND due_at < ?9)
                OR (?3 = 'upcoming' AND status = 'active' AND due_at IS NOT NULL AND due_at >= ?9))
           AND (?4 IS NULL OR priority = ?4)
           AND (?5 IS NULL OR project_id = ?5)
           AND (?6 IS NULL OR lower(tags_json) LIKE lower(?6))
           AND (?7 IS NULL OR lower(title) LIKE lower(?7))
           AND (?8 IS NULL OR status = ?8)
         {order_clause}
         LIMIT 500"
    );

    let stmt = db.prepare(sql).bind(&[
        JsValue::from_str(user_id),
        start_js,
        due_mode_js,
        priority_js,
        project_js,
        tag_pattern_js,
        search_pattern_js,
        status_js,
        JsValue::from_str(&now_iso),
    ])?;
    stmt.all().await?.results::<TaskRow>()
}

pub async fn get_task_by_id(
    db: &D1Database,
    task_id: &str,
    user_id: &str,
) -> Result<Option<TaskRow>> {
    let stmt = db
        .prepare(
            "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
             FROM tasks
             WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL
             LIMIT 1",
        )
        .bind(&[JsValue::from_str(task_id), JsValue::from_str(user_id)])?;
    stmt.first::<TaskRow>(None).await
}

pub async fn create_task(db: &D1Database, input: &NewTaskInput<'_>) -> Result<TaskRow> {
    let due_js = input.due_at.map(JsValue::from_str).unwrap_or(JsValue::NULL);
    let project_js = input
        .project_id
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let stmt = db
        .prepare(
            "INSERT INTO tasks (
                id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
             )
             VALUES (?1, ?2, ?3, 'active', ?4, ?5, ?6, ?7, NULL, ?8, ?8, NULL)",
        )
        .bind(&[
            JsValue::from_str(input.id),
            JsValue::from_str(input.user_id),
            JsValue::from_str(input.title),
            JsValue::from_str(input.priority.as_str()),
            due_js,
            project_js,
            JsValue::from_str(input.tags_json),
            JsValue::from_str(input.now_iso),
        ])?;
    stmt.run().await?;

    Ok(TaskRow {
        id: input.id.to_string(),
        user_id: input.user_id.to_string(),
        title: input.title.to_string(),
        status: "active".to_string(),
        priority: input.priority.as_str().to_string(),
        due_at: input.due_at.map(ToString::to_string),
        project_id: input.project_id.map(ToString::to_string),
        tags_json: input.tags_json.to_string(),
        completed_at: None,
        created_at: input.now_iso.to_string(),
        updated_at: input.now_iso.to_string(),
        deleted_at: None,
    })
}

pub async fn update_task(
    db: &D1Database,
    task_id: &str,
    user_id: &str,
    patch: &UpdateTaskInput<'_>,
    now_iso: &str,
) -> Result<Option<TaskRow>> {
    let Some(existing) = get_task_by_id(db, task_id, user_id).await? else {
        return Ok(None);
    };

    let title = patch
        .new_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(existing.title.as_str())
        .to_string();

    let status = match patch.new_status {
        Some("complete") | Some("completed") => "complete".to_string(),
        Some("active") => "active".to_string(),
        _ => existing.status.clone(),
    };

    let priority = patch
        .new_priority
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| existing.priority.clone());

    let due_at = if patch.update_due_at {
        patch.new_due_at.map(ToString::to_string)
    } else {
        existing.due_at.clone()
    };

    let project_id = if patch.update_project_id {
        patch.new_project_id.map(ToString::to_string)
    } else {
        existing.project_id.clone()
    };

    let tags_json = patch
        .new_tags_json
        .map(ToString::to_string)
        .unwrap_or_else(|| existing.tags_json.clone());

    let completed_at = if status == "complete" {
        existing
            .completed_at
            .clone()
            .or_else(|| Some(now_iso.to_string()))
    } else {
        None
    };

    let due_js = due_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let project_js = project_id
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let completed_js = completed_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let stmt = db
        .prepare(
            "UPDATE tasks
             SET title = ?1, status = ?2, priority = ?3, due_at = ?4, project_id = ?5, tags_json = ?6, completed_at = ?7, updated_at = ?8
             WHERE id = ?9 AND user_id = ?10 AND deleted_at IS NULL",
        )
        .bind(&[
            JsValue::from_str(&title),
            JsValue::from_str(&status),
            JsValue::from_str(&priority),
            due_js,
            project_js,
            JsValue::from_str(&tags_json),
            completed_js,
            JsValue::from_str(now_iso),
            JsValue::from_str(task_id),
            JsValue::from_str(user_id),
        ])?;
    stmt.run().await?;

    Ok(Some(TaskRow {
        id: existing.id,
        user_id: existing.user_id,
        title,
        status,
        priority,
        due_at,
        project_id,
        tags_json,
        completed_at,
        created_at: existing.created_at,
        updated_at: now_iso.to_string(),
        deleted_at: None,
    }))
}

pub async fn delete_task(
    db: &D1Database,
    task_id: &str,
    user_id: &str,
    now_iso: &str,
) -> Result<Option<TaskRow>> {
    let Some(existing) = get_task_by_id(db, task_id, user_id).await? else {
        return Ok(None);
    };

    let stmt = db
        .prepare(
            "UPDATE tasks SET deleted_at = ?1, updated_at = ?1
             WHERE id = ?2 AND user_id = ?3 AND deleted_at IS NULL",
        )
        .bind(&[
            JsValue::from_str(now_iso),
            JsValue::from_str(task_id),
            JsValue::from_str(user_id),
        ])?;
    stmt.run().await?;

    Ok(Some(TaskRow {
        deleted_at: Some(now_iso.to_string()),
        updated_at: now_iso.to_string(),
        ..existing
    }))
}

pub async fn upsert_task_lww(db: &D1Database, incoming: &TaskRow, user_id: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct UpdatedRow {
        updated_at: String,
    }

    let check = db
        .prepare("SELECT updated_at FROM tasks WHERE id = ?1 AND user_id = ?2 LIMIT 1")
        .bind(&[JsValue::from_str(&incoming.id), JsValue::from_str(user_id)])?;

    if let Some(existing) = check.first::<UpdatedRow>(None).await? {
        if existing.updated_at >= incoming.updated_at {
            return Ok(());
        }
    }

    let status = if incoming.status == "complete" {
        "complete"
    } else {
        "active"
    };
    let priority = Priority::from_str_lossy(&incoming.priority).as_str();
    let (_, clean_tags_json) = crate::db::models::parse_tags_input(&incoming.tags_json);

    let due_js = incoming
        .due_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let project_js = incoming
        .project_id
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let completed_js = incoming
        .completed_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let deleted_js = incoming
        .deleted_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let stmt = db
        .prepare(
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
             WHERE tasks.user_id = excluded.user_id AND excluded.updated_at > tasks.updated_at",
        )
        .bind(&[
            JsValue::from_str(&incoming.id),
            JsValue::from_str(user_id),
            JsValue::from_str(incoming.title.trim()),
            JsValue::from_str(status),
            JsValue::from_str(priority),
            due_js,
            project_js,
            JsValue::from_str(&clean_tags_json),
            completed_js,
            JsValue::from_str(&incoming.created_at),
            JsValue::from_str(&incoming.updated_at),
            deleted_js,
        ])?;
    stmt.run().await?;
    Ok(())
}

pub async fn list_tasks_since(
    db: &D1Database,
    user_id: &str,
    since_iso: Option<&str>,
) -> Result<Vec<TaskRow>> {
    match since_iso.map(str::trim).filter(|s| !s.is_empty()) {
        Some(since) => {
            let stmt = db
                .prepare(
                    "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                     FROM tasks
                     WHERE user_id = ?1 AND updated_at > ?2
                     ORDER BY updated_at ASC",
                )
                .bind(&[JsValue::from_str(user_id), JsValue::from_str(since)])?;
            stmt.all().await?.results::<TaskRow>()
        }
        None => {
            let stmt = db
                .prepare(
                    "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
                     FROM tasks
                     WHERE user_id = ?1 AND deleted_at IS NULL
                     ORDER BY created_at DESC",
                )
                .bind(&[JsValue::from_str(user_id)])?;
            stmt.all().await?.results::<TaskRow>()
        }
    }
}

pub async fn list_tasks_for_ai(
    db: &D1Database,
    user_id: &str,
    status_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<TaskRow>> {
    let status_js = match status_filter {
        Some("active") => JsValue::from_str("active"),
        Some("complete") | Some("completed") => JsValue::from_str("complete"),
        _ => JsValue::NULL,
    };

    let capped_limit = limit.clamp(1, 50) as f64;
    let stmt = db
        .prepare(
            "SELECT id, user_id, title, status, priority, due_at, project_id, tags_json, completed_at, created_at, updated_at, deleted_at
             FROM tasks
             WHERE user_id = ?1
               AND deleted_at IS NULL
               AND (?2 IS NULL OR status = ?2)
             ORDER BY created_at DESC
             LIMIT ?3",
        )
        .bind(&[
            JsValue::from_str(user_id),
            status_js,
            JsValue::from_f64(capped_limit),
        ])?;

    stmt.all().await?.results::<TaskRow>()
}
