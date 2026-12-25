use std::sync::{Arc, Mutex};

use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::db::LocalDb;
use crate::models::{
    AuthUser, ChatMessage, ChatResponse, ProjectRecord, RegisterSessionInfo, SessionInfo,
    TaskRecord, WorkspaceSnapshot,
};

#[derive(Deserialize)]
struct AuthResponse {
    token: String,
    user: AuthUser,
    recovery_code: Option<String>,
}

#[derive(Deserialize)]
struct RecoveryCodeResp {
    recovery_code: String,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: Option<String>,
}

#[derive(Serialize)]
struct SyncRequest {
    last_sync_at: Option<String>,
    projects: Vec<ProjectRecord>,
    tasks: Vec<TaskRecord>,
}

#[derive(Deserialize)]
struct SyncResponse {
    server_time: String,
    projects: Vec<ProjectRecord>,
    tasks: Vec<TaskRecord>,
}

#[derive(Deserialize)]
struct ApiChatReply {
    reply_text: String,
    tasks_mutated: bool,
}

async fn extract_api_error(resp: reqwest::Response) -> String {
    let status = resp.status();
    if let Ok(body) = resp.json::<ErrorResponse>().await {
        if let Some(msg) = body.error {
            return msg;
        }
    }
    format!("Lỗi máy chủ ({status})")
}

pub async fn login_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    email: &str,
    password: &str,
    server_url: &str,
) -> Result<SessionInfo, String> {
    let clean_url = server_url.trim().trim_end_matches('/');
    let resp = client
        .post(format!("{clean_url}/api/auth/login"))
        .json(&serde_json::json!({ "email": email, "password": password }))
        .send()
        .await
        .map_err(|e| format!("Không kết nối được server: {e}"))?;

    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }

    let data: AuthResponse = resp.json().await.map_err(|e| e.to_string())?;
    {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.save_session(&data.token, &data.user, clean_url)?;
    }

    let _ = sync_with_server(db, client).await;
    let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
    guard.get_session_info()
}

pub async fn register_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    username: &str,
    email: &str,
    password: &str,
    server_url: &str,
) -> Result<RegisterSessionInfo, String> {
    let clean_url = server_url.trim().trim_end_matches('/');
    let resp = client
        .post(format!("{clean_url}/api/auth/register"))
        .json(&serde_json::json!({
            "username": username,
            "email": email,
            "password": password
        }))
        .send()
        .await
        .map_err(|e| format!("Không kết nối được server: {e}"))?;

    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }

    let data: AuthResponse = resp.json().await.map_err(|e| e.to_string())?;
    {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.save_session(&data.token, &data.user, clean_url)?;
    }

    let _ = sync_with_server(db, client).await;
    let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
    Ok(RegisterSessionInfo {
        session: guard.get_session_info()?,
        recovery_code: data.recovery_code,
    })
}

pub async fn reset_password_remote(
    client: &Client,
    email: &str,
    recovery_code: &str,
    new_password: &str,
    server_url: &str,
) -> Result<String, String> {
    let clean_url = server_url.trim().trim_end_matches('/');
    let resp = client
        .post(format!("{clean_url}/api/auth/reset-password"))
        .json(&serde_json::json!({
            "email": email,
            "recovery_code": recovery_code,
            "new_password": new_password
        }))
        .send()
        .await
        .map_err(|e| format!("Không kết nối được server: {e}"))?;

    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }
    let data: RecoveryCodeResp = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data.recovery_code)
}

pub async fn change_password_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    current_password: &str,
    new_password: &str,
) -> Result<(), String> {
    let (server_url, token) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let token = guard
            .get_token()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let server_url = guard.get_server_url()?;
        (server_url, token)
    };

    let resp = client
        .post(format!("{server_url}/api/auth/change-password"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "current_password": current_password,
            "new_password": new_password
        }))
        .send()
        .await
        .map_err(|e| format!("Không kết nối được server: {e}"))?;

    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }
    Ok(())
}

pub async fn regenerate_recovery_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    current_password: &str,
) -> Result<String, String> {
    let (server_url, token) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let token = guard
            .get_token()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let server_url = guard.get_server_url()?;
        (server_url, token)
    };

    let resp = client
        .post(format!("{server_url}/api/auth/recovery-code"))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "current_password": current_password }))
        .send()
        .await
        .map_err(|e| format!("Không kết nối được server: {e}"))?;

    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }
    let data: RecoveryCodeResp = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data.recovery_code)
}

pub async fn sync_with_server(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
) -> Result<WorkspaceSnapshot, String> {
    let (server_url, token, last_sync_at, batch) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let token = guard
            .get_token()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let server_url = guard.get_server_url()?;
        let last_sync_at = guard.get_last_sync_at()?;
        let batch = guard.read_pending_batch()?;
        (server_url, token, last_sync_at, batch)
    };

    let req_body = SyncRequest {
        last_sync_at,
        projects: batch.projects,
        tasks: batch.tasks,
    };

    let resp = match client
        .post(format!("{server_url}/api/sync"))
        .bearer_auth(&token)
        .json(&req_body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(err) => {
            let err_msg = format!("Offline: không thể kết nối server ({err})");
            let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
            let _ = guard.set_sync_meta(false, None, Some(&err_msg));
            return guard.get_snapshot();
        }
    };

    if !resp.status().is_success() {
        let err_msg = extract_api_error(resp).await;
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let _ = guard.set_sync_meta(false, None, Some(&err_msg));
        return guard.get_snapshot();
    }

    let payload: SyncResponse = resp.json().await.map_err(|e| e.to_string())?;

    let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
    for project in &payload.projects {
        guard.upsert_project_lww(project)?;
    }
    for task in &payload.tasks {
        guard.upsert_task_lww(task)?;
    }
    guard.ack_pending_until(batch.max_seq)?;
    guard.set_sync_meta(true, Some(&payload.server_time), None)?;
    guard.get_snapshot()
}

pub async fn chat_with_miku_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    message: &str,
    history: &[ChatMessage],
    tz_offset_minutes: i32,
) -> Result<ChatResponse, String> {
    let (server_url, token, custom_key) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let token = guard
            .get_token()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let server_url = guard.get_server_url()?;
        let custom_key = guard.get_effective_custom_gemini_key()?;
        (server_url, token, custom_key)
    };

    let mut req = client
        .post(format!("{server_url}/api/chat"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "message": message,
            "history": history,
            "tz_offset_minutes": tz_offset_minutes
        }));
    if let Some(key) = custom_key {
        req = req.header("X-Gemini-Api-Key", key);
    }

    let resp = req
        .send()
        .await
        .map_err(|_| "Không kết nối được Miku AI (kiểm tra lại mạng).".to_string())?;

    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }

    let api_reply: ApiChatReply = resp.json().await.map_err(|e| e.to_string())?;
    let snapshot = if api_reply.tasks_mutated {
        sync_with_server(db, client).await?
    } else {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.get_snapshot()?
    };

    Ok(ChatResponse {
        reply_text: api_reply.reply_text,
        tasks_mutated: api_reply.tasks_mutated,
        snapshot,
    })
}
