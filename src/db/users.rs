use worker::{wasm_bindgen::JsValue, D1Database, Result};

use crate::db::models::UserRow;

const USER_COLS: &str = "id, username, email, password_hash, recovery_hash, created_at";

pub async fn find_user_by_email(db: &D1Database, email: &str) -> Result<Option<UserRow>> {
    let stmt = db
        .prepare(format!(
            "SELECT {USER_COLS} FROM users WHERE lower(email) = lower(?1) LIMIT 1"
        ))
        .bind(&[JsValue::from_str(email)])?;
    stmt.first::<UserRow>(None).await
}

pub async fn find_user_by_id(db: &D1Database, user_id: &str) -> Result<Option<UserRow>> {
    let stmt = db
        .prepare(format!(
            "SELECT {USER_COLS} FROM users WHERE id = ?1 LIMIT 1"
        ))
        .bind(&[JsValue::from_str(user_id)])?;
    stmt.first::<UserRow>(None).await
}

#[derive(serde::Deserialize)]
struct IdRow {
    #[allow(dead_code)]
    id: String,
}

pub async fn exists_by_email_or_username(
    db: &D1Database,
    email: &str,
    username: &str,
) -> Result<bool> {
    let stmt = db
        .prepare(
            "SELECT id FROM users
             WHERE lower(email) = lower(?1) OR lower(username) = lower(?2)
             LIMIT 1",
        )
        .bind(&[JsValue::from_str(email), JsValue::from_str(username)])?;
    let row = stmt.first::<IdRow>(None).await?;
    Ok(row.is_some())
}

pub async fn create_user(
    db: &D1Database,
    id: &str,
    username: &str,
    email: &str,
    password_hash: &str,
    recovery_hash: &str,
    created_at: &str,
) -> Result<UserRow> {
    let stmt = db
        .prepare(
            "INSERT INTO users (id, username, email, password_hash, recovery_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(&[
            JsValue::from_str(id),
            JsValue::from_str(username),
            JsValue::from_str(email),
            JsValue::from_str(password_hash),
            JsValue::from_str(recovery_hash),
            JsValue::from_str(created_at),
        ])?;
    stmt.run().await?;

    Ok(UserRow {
        id: id.to_string(),
        username: username.to_string(),
        email: email.to_string(),
        password_hash: password_hash.to_string(),
        recovery_hash: Some(recovery_hash.to_string()),
        created_at: created_at.to_string(),
    })
}

pub async fn update_user_password(
    db: &D1Database,
    user_id: &str,
    new_password_hash: &str,
) -> Result<()> {
    let stmt = db
        .prepare("UPDATE users SET password_hash = ?1 WHERE id = ?2")
        .bind(&[
            JsValue::from_str(new_password_hash),
            JsValue::from_str(user_id),
        ])?;
    stmt.run().await?;
    Ok(())
}

pub async fn update_user_recovery_hash(
    db: &D1Database,
    user_id: &str,
    new_recovery_hash: &str,
) -> Result<()> {
    let stmt = db
        .prepare("UPDATE users SET recovery_hash = ?1 WHERE id = ?2")
        .bind(&[
            JsValue::from_str(new_recovery_hash),
            JsValue::from_str(user_id),
        ])?;
    stmt.run().await?;
    Ok(())
}

pub async fn reset_user_password_and_recovery(
    db: &D1Database,
    user_id: &str,
    new_password_hash: &str,
    new_recovery_hash: &str,
) -> Result<()> {
    let stmt = db
        .prepare("UPDATE users SET password_hash = ?1, recovery_hash = ?2 WHERE id = ?3")
        .bind(&[
            JsValue::from_str(new_password_hash),
            JsValue::from_str(new_recovery_hash),
            JsValue::from_str(user_id),
        ])?;
    stmt.run().await?;
    Ok(())
}
