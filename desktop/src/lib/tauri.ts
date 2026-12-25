import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ChatMessage,
  ChatResponse,
  Priority,
  SessionInfo,
  TaskStatus,
  WorkspaceSnapshot,
} from "@/types/todo";

export const api = {
  getSession: () => invoke<SessionInfo>("get_session"),
  setServerUrl: (serverUrl: string) => invoke<void>("set_server_url", { serverUrl }),
  login: (email: string, password: string, serverUrl: string) =>
    invoke<SessionInfo>("login", { email, password, serverUrl }),
  register: (username: string, email: string, password: string, serverUrl: string) =>
    invoke<SessionInfo>("register", { username, email, password, serverUrl }),
  logout: () => invoke<void>("logout"),

  getSnapshot: () => invoke<WorkspaceSnapshot>("get_snapshot"),
  syncNow: () => invoke<WorkspaceSnapshot>("sync_now"),

  createProject: (name: string, color: string) =>
    invoke<WorkspaceSnapshot>("create_project", { name, color }),
  updateProject: (id: string, name: string, color: string) =>
    invoke<WorkspaceSnapshot>("update_project", { id, name, color }),
  deleteProject: (id: string) => invoke<WorkspaceSnapshot>("delete_project", { id }),

  createTask: (payload: {
    title: string;
    priority: Priority;
    dueAt: string | null;
    projectId: string | null;
    tags: string[];
  }) => invoke<WorkspaceSnapshot>("create_task", payload),

  updateTask: (payload: {
    id: string;
    title: string;
    status: TaskStatus;
    priority: Priority;
    dueAt: string | null;
    projectId: string | null;
    tags: string[];
  }) => invoke<WorkspaceSnapshot>("update_task", payload),

  deleteTask: (id: string) => invoke<WorkspaceSnapshot>("delete_task", { id }),

  chatWithMiku: (message: string, history: ChatMessage[], tzOffsetMinutes: number) =>
    invoke<ChatResponse>("chat_with_miku", { message, history, tzOffsetMinutes }),

  onWorkspaceUpdated: (cb: (snapshot: WorkspaceSnapshot) => void) =>
    listen<WorkspaceSnapshot>("workspace-updated", (event) => cb(event.payload)),
};
