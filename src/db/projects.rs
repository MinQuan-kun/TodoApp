use worker::{wasm_bindgen::JsValue, D1Database, Result};

use crate::db::models::{normalize_project_color, ProjectRow};

pub async fn list_projects(db: &D1Database, user_id: &str) -> Result<Vec<ProjectRow>> {
    let stmt = db
        .prepare(
            "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
             FROM projects
             WHERE user_id = ?1 AND deleted_at IS NULL
             ORDER BY created_at ASC",
        )
        .bind(&[JsValue::from_str(user_id)])?;
    stmt.all().await?.results::<ProjectRow>()
}

pub async fn get_project_by_id(
    db: &D1Database,
    project_id: &str,
    user_id: &str,
) -> Result<Option<ProjectRow>> {
    let stmt = db
        .prepare(
            "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
             FROM projects
             WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL
             LIMIT 1",
        )
        .bind(&[JsValue::from_str(project_id), JsValue::from_str(user_id)])?;
    stmt.first::<ProjectRow>(None).await
}

pub async fn find_project_by_name(
    db: &D1Database,
    user_id: &str,
    name: &str,
) -> Result<Option<ProjectRow>> {
    let stmt = db
        .prepare(
            "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
             FROM projects
             WHERE user_id = ?1 AND lower(name) = lower(?2) AND deleted_at IS NULL
             LIMIT 1",
        )
        .bind(&[JsValue::from_str(user_id), JsValue::from_str(name.trim())])?;
    stmt.first::<ProjectRow>(None).await
}

pub async fn create_project(
    db: &D1Database,
    id: &str,
    user_id: &str,
    name: &str,
    color: Option<&str>,
    now_iso: &str,
) -> Result<ProjectRow> {
    let clean_color = normalize_project_color(color);
    let clean_name = name.trim().to_string();

    let stmt = db
        .prepare(
            "INSERT INTO projects (id, user_id, name, color, created_at, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, NULL)",
        )
        .bind(&[
            JsValue::from_str(id),
            JsValue::from_str(user_id),
            JsValue::from_str(&clean_name),
            JsValue::from_str(&clean_color),
            JsValue::from_str(now_iso),
        ])?;
    stmt.run().await?;

    Ok(ProjectRow {
        id: id.to_string(),
        user_id: user_id.to_string(),
        name: clean_name,
        color: clean_color,
        created_at: now_iso.to_string(),
        updated_at: now_iso.to_string(),
        deleted_at: None,
    })
}

pub async fn update_project(
    db: &D1Database,
    project_id: &str,
    user_id: &str,
    name: Option<&str>,
    color: Option<&str>,
    now_iso: &str,
) -> Result<Option<ProjectRow>> {
    let Some(existing) = get_project_by_id(db, project_id, user_id).await? else {
        return Ok(None);
    };

    let next_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(existing.name.as_str())
        .to_string();
    let next_color = match color {
        Some(c) => normalize_project_color(Some(c)),
        None => existing.color.clone(),
    };

    let stmt = db
        .prepare(
            "UPDATE projects SET name = ?1, color = ?2, updated_at = ?3
             WHERE id = ?4 AND user_id = ?5 AND deleted_at IS NULL",
        )
        .bind(&[
            JsValue::from_str(&next_name),
            JsValue::from_str(&next_color),
            JsValue::from_str(now_iso),
            JsValue::from_str(project_id),
            JsValue::from_str(user_id),
        ])?;
    stmt.run().await?;

    Ok(Some(ProjectRow {
        id: existing.id,
        user_id: existing.user_id,
        name: next_name,
        color: next_color,
        created_at: existing.created_at,
        updated_at: now_iso.to_string(),
        deleted_at: None,
    }))
}

pub async fn soft_delete_project(
    db: &D1Database,
    project_id: &str,
    user_id: &str,
    now_iso: &str,
) -> Result<Option<ProjectRow>> {
    let Some(existing) = get_project_by_id(db, project_id, user_id).await? else {
        return Ok(None);
    };

    let detach = db
        .prepare(
            "UPDATE tasks SET project_id = NULL, updated_at = ?1
             WHERE project_id = ?2 AND user_id = ?3 AND deleted_at IS NULL",
        )
        .bind(&[
            JsValue::from_str(now_iso),
            JsValue::from_str(project_id),
            JsValue::from_str(user_id),
        ])?;
    detach.run().await?;

    let del = db
        .prepare(
            "UPDATE projects SET deleted_at = ?1, updated_at = ?1
             WHERE id = ?2 AND user_id = ?3 AND deleted_at IS NULL",
        )
        .bind(&[
            JsValue::from_str(now_iso),
            JsValue::from_str(project_id),
            JsValue::from_str(user_id),
        ])?;
    del.run().await?;

    Ok(Some(ProjectRow {
        deleted_at: Some(now_iso.to_string()),
        updated_at: now_iso.to_string(),
        ..existing
    }))
}

pub async fn upsert_project_lww(
    db: &D1Database,
    incoming: &ProjectRow,
    user_id: &str,
) -> Result<()> {
    let check = db
        .prepare("SELECT updated_at FROM projects WHERE id = ?1 AND user_id = ?2 LIMIT 1")
        .bind(&[JsValue::from_str(&incoming.id), JsValue::from_str(user_id)])?;

    #[derive(serde::Deserialize)]
    struct UpdatedRow {
        updated_at: String,
    }

    if let Some(existing) = check.first::<UpdatedRow>(None).await? {
        if existing.updated_at >= incoming.updated_at {
            return Ok(());
        }
    }

    let deleted_js = incoming
        .deleted_at
        .as_deref()
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);

    let stmt = db
        .prepare(
            "INSERT INTO projects (id, user_id, name, color, created_at, updated_at, deleted_at, received_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               color = excluded.color,
               updated_at = excluded.updated_at,
               deleted_at = excluded.deleted_at,
                received_at = excluded.received_at
             WHERE projects.user_id = excluded.user_id AND excluded.updated_at > projects.updated_at",
        )
        .bind(&[
            JsValue::from_str(&incoming.id),
            JsValue::from_str(user_id),
            JsValue::from_str(incoming.name.trim()),
            JsValue::from_str(&normalize_project_color(Some(&incoming.color))),
            JsValue::from_str(&incoming.created_at),
            JsValue::from_str(&incoming.updated_at),
            deleted_js,
        ])?;
    stmt.run().await?;
    Ok(())
}

pub async fn list_projects_since(
    db: &D1Database,
    user_id: &str,
    since_iso: Option<&str>,
) -> Result<Vec<ProjectRow>> {
    match since_iso.map(str::trim).filter(|s| !s.is_empty()) {
        Some(since) => {
            let stmt = db
                .prepare(
                    "SELECT id, user_id, name, color, created_at, updated_at, deleted_at
                     FROM projects
                     WHERE user_id = ?1 AND (updated_at >= ?2 OR received_at >= ?2)
                     ORDER BY updated_at ASC",
                )
                .bind(&[JsValue::from_str(user_id), JsValue::from_str(since)])?;
            stmt.all().await?.results::<ProjectRow>()
        }
        None => list_projects(db, user_id).await,
    }
}
