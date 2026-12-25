use chrono::{DateTime, Utc};
use serde::Deserialize;
use worker::{wasm_bindgen::JsValue, D1Database, Result};

use crate::db::models::{date_filter_start_iso, DateFilter, TaskFilter, TaskRow, PAGE_LIMIT};

#[derive(Debug, Clone)]
pub struct WorkspaceQueryResult {
    pub tasks: Vec<TaskRow>,
    pub active_count: usize,
    pub complete_count: usize,
    pub page: usize,
    pub total_pages: usize,
}

#[derive(Debug, Deserialize)]
struct TaskCountsRow {
    active_count: usize,
    complete_count: usize,
}

pub async fn query_workspace_tasks(
    db: &D1Database,
    user_id: &str,
    date_filter: DateFilter,
    task_filter: TaskFilter,
    requested_page: usize,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> Result<WorkspaceQueryResult> {
    let start_iso = date_filter_start_iso(date_filter, now_utc, tz_offset_minutes);
    let start_js = start_iso
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let count_stmt = db
        .prepare(
            "SELECT
                COALESCE(SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END), 0) AS active_count,
                COALESCE(SUM(CASE WHEN status = 'complete' THEN 1 ELSE 0 END), 0) AS complete_count
             FROM tasks
             WHERE user_id = ?1
               AND (?2 IS NULL OR created_at >= ?2)",
        )
        .bind(&[JsValue::from_str(user_id), start_js.clone()])?;

    let counts = count_stmt
        .first::<TaskCountsRow>(None)
        .await?
        .unwrap_or(TaskCountsRow {
            active_count: 0,
            complete_count: 0,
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

    let list_stmt = db
        .prepare(
            "SELECT id, user_id, title, status, completed_at, created_at, updated_at
             FROM tasks
             WHERE user_id = ?1
               AND (?2 IS NULL OR created_at >= ?2)
               AND (?3 IS NULL OR status = ?3)
             ORDER BY created_at DESC
             LIMIT ?4 OFFSET ?5",
        )
        .bind(&[
            JsValue::from_str(user_id),
            start_js,
            status_js,
            JsValue::from_f64(PAGE_LIMIT as f64),
            JsValue::from_f64(offset as f64),
        ])?;

    let tasks = list_stmt.all().await?.results::<TaskRow>()?;

    Ok(WorkspaceQueryResult {
        tasks,
        active_count: counts.active_count,
        complete_count: counts.complete_count,
        page,
        total_pages: if filtered_total == 0 { 0 } else { total_pages },
    })
}

pub async fn get_task_by_id(
    db: &D1Database,
    task_id: &str,
    user_id: &str,
) -> Result<Option<TaskRow>> {
    let stmt = db
        .prepare(
            "SELECT id, user_id, title, status, completed_at, created_at, updated_at
             FROM tasks WHERE id = ?1 AND user_id = ?2 LIMIT 1",
        )
        .bind(&[JsValue::from_str(task_id), JsValue::from_str(user_id)])?;
    stmt.first::<TaskRow>(None).await
}

pub async fn create_task(
    db: &D1Database,
    id: &str,
    user_id: &str,
    title: &str,
    now_iso: &str,
) -> Result<TaskRow> {
    let stmt = db
        .prepare(
            "INSERT INTO tasks (id, user_id, title, status, completed_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'active', NULL, ?4, ?4)",
        )
        .bind(&[
            JsValue::from_str(id),
            JsValue::from_str(user_id),
            JsValue::from_str(title),
            JsValue::from_str(now_iso),
        ])?;
    stmt.run().await?;

    Ok(TaskRow {
        id: id.to_string(),
        user_id: user_id.to_string(),
        title: title.to_string(),
        status: "active".to_string(),
        completed_at: None,
        created_at: now_iso.to_string(),
        updated_at: now_iso.to_string(),
    })
}

pub async fn update_task(
    db: &D1Database,
    task_id: &str,
    user_id: &str,
    new_title: Option<&str>,
    new_status: Option<&str>,
    now_iso: &str,
) -> Result<Option<TaskRow>> {
    let Some(existing) = get_task_by_id(db, task_id, user_id).await? else {
        return Ok(None);
    };

    let title = new_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(existing.title.as_str())
        .to_string();

    let status = match new_status {
        Some("complete") | Some("completed") => "complete".to_string(),
        Some("active") => "active".to_string(),
        _ => existing.status.clone(),
    };

    let completed_at = if status == "complete" {
        existing
            .completed_at
            .clone()
            .or_else(|| Some(now_iso.to_string()))
    } else {
        None
    };

    let completed_js = completed_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let stmt = db
        .prepare(
            "UPDATE tasks
             SET title = ?1, status = ?2, completed_at = ?3, updated_at = ?4
             WHERE id = ?5 AND user_id = ?6",
        )
        .bind(&[
            JsValue::from_str(&title),
            JsValue::from_str(&status),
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
        completed_at,
        created_at: existing.created_at,
        updated_at: now_iso.to_string(),
    }))
}

pub async fn delete_task(db: &D1Database, task_id: &str, user_id: &str) -> Result<Option<TaskRow>> {
    let Some(existing) = get_task_by_id(db, task_id, user_id).await? else {
        return Ok(None);
    };

    let stmt = db
        .prepare("DELETE FROM tasks WHERE id = ?1 AND user_id = ?2")
        .bind(&[JsValue::from_str(task_id), JsValue::from_str(user_id)])?;
    stmt.run().await?;

    Ok(Some(existing))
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
            "SELECT id, user_id, title, status, completed_at, created_at, updated_at
             FROM tasks
             WHERE user_id = ?1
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
