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
    proposal: Option<serde_json::Value>,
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
    // Timer, manual and post-edit syncs share the same SQLite queue.
    static SYNC_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _sync = SYNC_LOCK.lock().await;
    let (server_url, token, mut last_sync_at, batch) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let token = guard
            .get_token()?
            .ok_or_else(|| "Chưa đăng nhập.".to_string())?;
        let server_url = guard.get_server_url()?;
        let last_sync_at = guard.get_last_sync_at()?;
        let batch = guard.read_pending_batch()?;
        (server_url, token, last_sync_at, batch)
    };

    // Upload projects first. Each task can require three D1 statements.
    // Retry unacknowledged chunks with their original LWW timestamps on failure.
    let mut projects = batch.projects.into_iter();
    let mut tasks = batch.tasks.into_iter();
    loop {
        let project_chunk: Vec<_> = projects.by_ref().take(15).collect();
        let task_chunk = tasks.by_ref().take(15 - project_chunk.len()).collect();
        let req_body = SyncRequest {
            last_sync_at,
            projects: project_chunk,
            tasks: task_chunk,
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
        if guard.get_token()?.as_deref() != Some(token.as_str())
            || guard.get_server_url()? != server_url
        {
            return Err("Phiên đồng bộ đã thay đổi.".into());
        }
        for project in &payload.projects {
            guard.upsert_project_lww(project)?;
        }
        for task in &payload.tasks {
            guard.upsert_task_lww(task)?;
        }
        if projects.len() == 0 && tasks.len() == 0 {
            guard.ack_pending_until(batch.max_seq)?;
            guard.set_sync_meta(true, Some(&payload.server_time), None)?;
            return guard.get_snapshot();
        }
        last_sync_at = Some(payload.server_time);
    }
}

pub async fn chat_with_miku_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    message: &str,
    history: &[ChatMessage],
    tz_offset_minutes: i32,
) -> Result<ChatResponse, String> {
    require_synced(db, client).await?;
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
        .post(format!("{server_url}/api/chat/preview"))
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
        proposal: api_reply.proposal,
        snapshot,
    })
}

async fn require_synced(db: &Arc<Mutex<LocalDb>>, client: &Client) -> Result<(), String> {
    let snap = sync_with_server(db, client).await?;
    if !snap.sync_status.is_online || snap.sync_status.pending_count > 0 {
        return Err("Chưa thể đồng bộ. Vui lòng kiểm tra mạng rồi thử lại.".into());
    }
    Ok(())
}
pub async fn confirm_remote(
    db: &Arc<Mutex<LocalDb>>,
    client: &Client,
    id: String,
    selected: Vec<usize>,
) -> Result<ChatResponse, String> {
    require_synced(db, client).await?;
    let (url, token) = {
        let guard = db.lock().map_err(|_| "DB lock error")?;
        (
            guard.get_server_url()?,
            guard.get_token()?.ok_or("Chưa đăng nhập.")?,
        )
    };
    let resp = client
        .post(format!("{url}/api/chat/confirm"))
        .bearer_auth(token)
        .json(&serde_json::json!({"id":id,"selected":selected}))
        .send()
        .await
        .map_err(|_| "Không kết nối được Miku.")?;
    if !resp.status().is_success() {
        return Err(extract_api_error(resp).await);
    }
    let reply: ApiChatReply = resp.json().await.map_err(|e| e.to_string())?;
    Ok(ChatResponse {
        reply_text: reply.reply_text,
        proposal: None,
        tasks_mutated: reply.tasks_mutated,
        snapshot: sync_with_server(db, client).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{TaskCreate, TaskUpdate};

    #[test]
    #[ignore = "Requires a local Wrangler server on port 8799 with D1 migrations applied"]
    fn offline_edits_reach_second_device() {
        tauri::async_runtime::block_on(async {
            let url = "http://127.0.0.1:8799";
            let client = Client::new();
            let email = format!("qa-{}@example.test", uuid::Uuid::new_v4());
            let password = uuid::Uuid::new_v4().to_string();
            let device = || Arc::new(Mutex::new(LocalDb::open_in_memory().unwrap()));
            let db = device();
            register_remote(&db, &client, &email[..15], &email, &password, url)
                .await
                .unwrap();
            let id = {
                let local = db.lock().unwrap();
                local.set_server_url("http://127.0.0.1:1").unwrap();
                local
                    .create_task_local(TaskCreate {
                        title: "Báo cáo",
                        priority: "high",
                        due_at: None,
                        project_id: None,
                        tags: &[],
                        notes: "",
                        subtasks: &[],
                        recurrence: "none",
                    })
                    .unwrap()
                    .id
            };
            let offline = sync_with_server(&db, &client).await.unwrap();
            assert!(!offline.sync_status.is_online);
            assert_eq!(offline.sync_status.pending_count, 1);
            let due = "2027-01-03T10:00:00.000Z";
            {
                let local = db.lock().unwrap();
                local
                    .update_task_local(
                        &id,
                        TaskUpdate {
                            title: "Báo cáo tháng",
                            priority: "high",
                            status: "active",
                            due_at: Some(due.into()),
                            project_id: None,
                            tags: &[],
                            notes: "Ghi chú",
                            subtasks: &[],
                            recurrence: "none",
                            tz_offset_minutes: -420,
                        },
                    )
                    .unwrap();
                local.set_server_url(url).unwrap();
            }
            // Second device pulls after the edit but before the offline device uploads.
            let other = device();
            login_remote(&other, &client, &email, &password, url)
                .await
                .unwrap();
            assert!(other
                .lock()
                .unwrap()
                .get_snapshot()
                .unwrap()
                .tasks
                .is_empty());
            require_synced(&db, &client).await.unwrap();
            let snap = sync_with_server(&other, &client).await.unwrap();
            assert_eq!(snap.tasks.len(), 1);
            assert_eq!(snap.tasks[0].due_at.as_deref(), Some(due));
            assert_eq!(snap.tasks[0].title, "Báo cáo tháng");
            assert_eq!(snap.tasks[0].notes, "Ghi chú");
            db.lock().unwrap().delete_task_local(&id).unwrap();
            require_synced(&db, &client).await.unwrap();
            let trash = sync_with_server(&other, &client).await.unwrap();
            assert!(trash.tasks[0].deleted_at.is_some());
            other.lock().unwrap().restore_task_local(&id).unwrap();
            require_synced(&other, &client).await.unwrap();
            let restored = sync_with_server(&db, &client).await.unwrap();
            assert!(restored.tasks[0].deleted_at.is_none());
            {
                let local = db.lock().unwrap();
                for _ in 0..32 {
                    local
                        .create_task_local(TaskCreate {
                            title: "Ôn bài",
                            priority: "medium",
                            due_at: None,
                            project_id: None,
                            tags: &[],
                            notes: "",
                            subtasks: &[],
                            recurrence: "none",
                        })
                        .unwrap();
                }
                let changes = local
                    .get_snapshot()
                    .unwrap()
                    .tasks
                    .into_iter()
                    .map(|mut task| {
                        task.due_at = Some(due.into());
                        crate::db::TaskChange::Save {
                            task: Box::new(task),
                        }
                    })
                    .collect();
                local.change_tasks(changes, -420).unwrap();
            }
            require_synced(&db, &client).await.unwrap();
            let bulk = sync_with_server(&other, &client).await.unwrap();
            assert_eq!(bulk.tasks.len(), 33);
            assert!(bulk.tasks.iter().all(|t| t.due_at.as_deref() == Some(due)));
        });
    }
}
