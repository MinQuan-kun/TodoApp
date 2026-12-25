use std::sync::{Arc, Mutex};

use reqwest::Client;
use tauri::{AppHandle, Emitter, State};

use crate::db::LocalDb;
use crate::models::{ChatMessage, ChatResponse, SessionInfo, WorkspaceSnapshot};
use crate::sync;

pub struct AppState {
    pub db: Arc<Mutex<LocalDb>>,
    pub client: Client,
}

fn spawn_background_sync(state: &AppState, app: &AppHandle) {
    let db = state.db.clone();
    let client = state.client.clone();
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(snapshot) = sync::sync_with_server(&db, &client).await {
            let _ = app_handle.emit("workspace-updated", snapshot);
        }
    });
}

#[tauri::command]
pub fn get_session(state: State<'_, AppState>) -> Result<SessionInfo, String> {
    let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
    guard.get_session_info()
}

#[tauri::command]
pub fn set_server_url(state: State<'_, AppState>, server_url: String) -> Result<(), String> {
    let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
    guard.set_server_url(&server_url)
}

#[tauri::command]
pub async fn login(
    state: State<'_, AppState>,
    email: String,
    password: String,
    server_url: String,
) -> Result<SessionInfo, String> {
    sync::login_remote(&state.db, &state.client, &email, &password, &server_url).await
}

#[tauri::command]
pub async fn register(
    state: State<'_, AppState>,
    username: String,
    email: String,
    password: String,
    server_url: String,
) -> Result<SessionInfo, String> {
    sync::register_remote(
        &state.db,
        &state.client,
        &username,
        &email,
        &password,
        &server_url,
    )
    .await
}

#[tauri::command]
pub fn logout(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
    guard.clear_session()
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<WorkspaceSnapshot, String> {
    let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
    guard.get_snapshot()
}

#[tauri::command]
pub async fn sync_now(state: State<'_, AppState>) -> Result<WorkspaceSnapshot, String> {
    sync::sync_with_server(&state.db, &state.client).await
}

#[tauri::command]
pub fn create_project(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    color: String,
) -> Result<WorkspaceSnapshot, String> {
    let snap = {
        let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.create_project_local(&name, &color)?;
        guard.get_snapshot()?
    };
    spawn_background_sync(&state, &app);
    Ok(snap)
}

#[tauri::command]
pub fn update_project(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    color: String,
) -> Result<WorkspaceSnapshot, String> {
    let snap = {
        let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.update_project_local(&id, &name, &color)?;
        guard.get_snapshot()?
    };
    spawn_background_sync(&state, &app);
    Ok(snap)
}

#[tauri::command]
pub fn delete_project(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<WorkspaceSnapshot, String> {
    let snap = {
        let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.delete_project_local(&id)?;
        guard.get_snapshot()?
    };
    spawn_background_sync(&state, &app);
    Ok(snap)
}

#[tauri::command]
pub fn create_task(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    priority: String,
    due_at: Option<String>,
    project_id: Option<String>,
    tags: Vec<String>,
) -> Result<WorkspaceSnapshot, String> {
    let snap = {
        let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.create_task_local(&title, &priority, due_at, project_id, &tags)?;
        guard.get_snapshot()?
    };
    spawn_background_sync(&state, &app);
    Ok(snap)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn update_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    title: String,
    status: String,
    priority: String,
    due_at: Option<String>,
    project_id: Option<String>,
    tags: Vec<String>,
) -> Result<WorkspaceSnapshot, String> {
    let snap = {
        let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.update_task_local(
            &id,
            crate::db::TaskUpdate {
                title: &title,
                status: &status,
                priority: &priority,
                due_at,
                project_id,
                tags: &tags,
            },
        )?;
        guard.get_snapshot()?
    };
    spawn_background_sync(&state, &app);
    Ok(snap)
}

#[tauri::command]
pub fn delete_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<WorkspaceSnapshot, String> {
    let snap = {
        let guard = state.db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.delete_task_local(&id)?;
        guard.get_snapshot()?
    };
    spawn_background_sync(&state, &app);
    Ok(snap)
}

#[tauri::command]
pub async fn chat_with_miku(
    state: State<'_, AppState>,
    message: String,
    history: Vec<ChatMessage>,
    tz_offset_minutes: i32,
) -> Result<ChatResponse, String> {
    sync::chat_with_miku_remote(
        &state.db,
        &state.client,
        &message,
        &history,
        tz_offset_minutes,
    )
    .await
}
