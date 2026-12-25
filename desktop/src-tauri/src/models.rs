use serde::{Deserialize, Serialize};

pub const DEFAULT_SERVER_URL: &str = "https://todoapp-rust.minquan-kun.workers.dev";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    pub user: Option<AuthUser>,
    pub server_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterSessionInfo {
    pub session: SessionInfo,
    pub recovery_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettings {
    pub mode: String,
    pub has_custom_key: bool,
    pub masked_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubtaskItem {
    pub id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRecord {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub status: String,
    pub priority: String,
    pub due_at: Option<String>,
    pub project_id: Option<String>,
    pub tags_json: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_empty_array_json")]
    pub subtasks_json: String,
    #[serde(default = "default_recurrence")]
    pub recurrence: String,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

fn default_empty_array_json() -> String {
    "[]".to_string()
}

fn default_recurrence() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskDto {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub status: String,
    pub priority: String,
    pub due_at: Option<String>,
    pub project_id: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
    pub subtasks: Vec<SubtaskItem>,
    pub recurrence: String,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

impl From<TaskRecord> for TaskDto {
    fn from(r: TaskRecord) -> Self {
        let tags = serde_json::from_str::<Vec<String>>(&r.tags_json).unwrap_or_default();
        let subtasks =
            serde_json::from_str::<Vec<SubtaskItem>>(&r.subtasks_json).unwrap_or_default();
        Self {
            id: r.id,
            user_id: r.user_id,
            title: r.title,
            status: r.status,
            priority: r.priority,
            due_at: r.due_at,
            project_id: r.project_id,
            tags,
            notes: r.notes,
            subtasks,
            recurrence: r.recurrence,
            completed_at: r.completed_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncStatus {
    pub pending_count: usize,
    pub last_sync_at: Option<String>,
    pub is_online: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub projects: Vec<ProjectRecord>,
    pub tasks: Vec<TaskDto>,
    pub sync_status: SyncStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub reply_text: String,
    pub tasks_mutated: bool,
    pub proposal: Option<serde_json::Value>,
    pub snapshot: WorkspaceSnapshot,
}
