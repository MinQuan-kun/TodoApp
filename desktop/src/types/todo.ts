export type Priority = "high" | "medium" | "low";
export type TaskStatus = "active" | "complete";
export type Recurrence = "none" | "daily" | "weekly" | "monthly";
export type SmartView =
  "all" | "today" | "upcoming" | "overdue" | "high" | "completed";
export type SortMode = "newest" | "due" | "priority";

export interface AuthUser {
  id: string;
  username: string;
  email: string;
}

export interface SessionInfo {
  user: AuthUser | null;
  server_url: string;
}

export interface RegisterSessionInfo {
  session: SessionInfo;
  recovery_code: string | null;
}

export interface AiSettings {
  mode: "system" | "custom";
  has_custom_key: boolean;
  masked_key: string;
}

export interface SubtaskItem {
  id: string;
  title: string;
  done: boolean;
}

export interface Project {
  id: string;
  user_id: string;
  name: string;
  color: string;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface Task {
  id: string;
  user_id: string;
  title: string;
  status: TaskStatus;
  priority: Priority;
  due_at: string | null;
  project_id: string | null;
  tags: string[];
  notes: string;
  subtasks: SubtaskItem[];
  recurrence: Recurrence;
  completed_at: string | null;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface SyncStatus {
  pending_count: number;
  last_sync_at: string | null;
  is_online: boolean;
  last_error: string | null;
}

export interface WorkspaceSnapshot {
  projects: Project[];
  tasks: Task[];
  sync_status: SyncStatus;
}

export interface ChatMessage {
  role: "user" | "model";
  text: string;
}

export type Proposal = {
  id: string;
  expires: number;
  items: {
    action: "create_task" | "update_task" | "delete_task";
    args: Record<string, string | string[]>;
    before:
      | (Omit<Task, "tags" | "subtasks"> & {
          tags_json: string;
          subtasks_json: string;
        })
      | null;
  }[];
};
export interface ChatResponse {
  proposal?: Proposal | null;
  reply_text: string;
  tasks_mutated: boolean;
  snapshot: WorkspaceSnapshot;
}
