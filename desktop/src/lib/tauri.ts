import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AiSettings,
  ChatMessage,
  ChatResponse,
  Priority,
  Recurrence,
  RegisterSessionInfo,
  SessionInfo,
  SubtaskItem,
  TaskStatus,
  WorkspaceSnapshot,
} from "@/types/todo";

export const api = {
  getSession: () => invoke<SessionInfo>("get_session"),
  setServerUrl: (serverUrl: string) =>
    invoke<void>("set_server_url", { serverUrl }),
  getAiSettings: () => invoke<AiSettings>("get_ai_settings"),
  setAiSettings: (mode: "system" | "custom", customKey: string | null) =>
    invoke<AiSettings>("set_ai_settings", { mode, customKey }),

  login: (email: string, password: string, serverUrl: string) =>
    invoke<SessionInfo>("login", { email, password, serverUrl }),
  register: (
    username: string,
    email: string,
    password: string,
    serverUrl: string,
  ) =>
    invoke<RegisterSessionInfo>("register", {
      username,
      email,
      password,
      serverUrl,
    }),
  resetPassword: (
    email: string,
    recoveryCode: string,
    newPassword: string,
    serverUrl: string,
  ) =>
    invoke<string>("reset_password", {
      email,
      recoveryCode,
      newPassword,
      serverUrl,
    }),
  changePassword: (currentPassword: string, newPassword: string) =>
    invoke<void>("change_password", { currentPassword, newPassword }),
  regenerateRecovery: (currentPassword: string) =>
    invoke<string>("regenerate_recovery", { currentPassword }),
  logout: () => invoke<void>("logout"),

  getSnapshot: () => invoke<WorkspaceSnapshot>("get_snapshot"),
  syncNow: () => invoke<WorkspaceSnapshot>("sync_now"),

  createProject: (name: string, color: string) =>
    invoke<WorkspaceSnapshot>("create_project", { name, color }),
  updateProject: (id: string, name: string, color: string) =>
    invoke<WorkspaceSnapshot>("update_project", { id, name, color }),
  deleteProject: (id: string) =>
    invoke<WorkspaceSnapshot>("delete_project", { id }),

  changeTasks: (
    changes: (
      | { kind: "delete"; id: string }
      | { kind: "save"; task: import("../types/todo").Task }
    )[],
  ) =>
    invoke<void>("change_tasks", {
      changes,
      tzOffsetMinutes: new Date().getTimezoneOffset(),
    }),

  createTask: (payload: {
    title: string;
    priority: Priority;
    dueAt: string | null;
    projectId: string | null;
    tags: string[];
    notes: string;
    subtasks: SubtaskItem[];
    recurrence: Recurrence;
  }) => invoke<WorkspaceSnapshot>("create_task", payload),

  updateTask: (payload: {
    id: string;
    title: string;
    status: TaskStatus;
    priority: Priority;
    dueAt: string | null;
    projectId: string | null;
    tags: string[];
    notes: string;
    subtasks: SubtaskItem[];
    recurrence: Recurrence;
    tzOffsetMinutes: number;
  }) => invoke<WorkspaceSnapshot>("update_task", payload),

  toggleSubtask: (taskId: string, subtaskId: string) =>
    invoke<WorkspaceSnapshot>("toggle_subtask", { taskId, subtaskId }),

  restoreTask: (id: string) =>
    invoke<WorkspaceSnapshot>("restore_task", { id }),
  confirmMiku: (id: string, selected: number[]) =>
    invoke<ChatResponse>("confirm_miku", { id, selected }),
  deleteTask: (id: string) => invoke<WorkspaceSnapshot>("delete_task", { id }),

  chatWithMiku: (
    message: string,
    history: ChatMessage[],
    tzOffsetMinutes: number,
  ) =>
    invoke<ChatResponse>("chat_with_miku", {
      message,
      history,
      tzOffsetMinutes,
    }),

  onWorkspaceUpdated: (cb: (snapshot: WorkspaceSnapshot) => void) =>
    listen<WorkspaceSnapshot>("workspace-updated", (event) =>
      cb(event.payload),
    ),
};
