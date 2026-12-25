import { createRoot } from "react-dom/client";
import Workspace from "./Workspace";
import type { Store } from "./model";
import type { Task, WorkspaceSnapshot, AiSettings } from "../types/todo";
import "./theme.css";
const keyName = "todoapp_custom_gemini_key_v1",
  modeName = "todoapp_gemini_mode_v1";
async function request(
  path: string,
  method = "GET",
  body?: unknown,
  ai = false,
) {
  const headers = new Headers({ "Content-Type": "application/json" });
  if (ai && localStorage.getItem(modeName) === "custom") {
    const key = localStorage.getItem(keyName);
    if (!key) throw Error("Hãy lưu khóa Gemini cá nhân trong Cài đặt.");
    headers.set("X-Gemini-Api-Key", key);
  }
  const res = await fetch("/api/" + path, {
    method,
    headers,
    body: JSON.stringify(body),
    cache: "no-store",
  });
  if (res.status === 401) location.assign("/login");
  const data = await res.json();
  if (!res.ok) throw Error(data.error || "Không thể lưu thay đổi.");
  return data;
}
async function snapshot(query = ""): Promise<WorkspaceSnapshot> {
  const data = await request("workspace" + query);
  return {
    projects: data.projects,
    tasks: data.tasks.map(
      (row: Task & { tags_json: string; subtasks_json: string }) => ({
        ...row,
        tags: JSON.parse(row.tags_json),
        subtasks: JSON.parse(row.subtasks_json),
      }),
    ),
    sync_status: {
      pending_count: 0,
      is_online: navigator.onLine,
      last_error: null,
      last_sync_at: null,
    },
  };
}
async function settings(): Promise<AiSettings> {
  return {
    mode: localStorage.getItem(modeName) === "custom" ? "custom" : "system",
    has_custom_key: !!localStorage.getItem(keyName),
    masked_key: "",
  };
}
const store: Store = {
  load: snapshot,
  week: async (start, end) =>
    (await snapshot("?" + new URLSearchParams({ start, end }))).tasks,
  async change(c) {
    switch (c.kind) {
      case "save":
        await request(
          c.task ? "tasks/" + c.task.id : "tasks",
          c.task ? "PUT" : "POST",
          {
            ...c.value,
            due_at: c.value.due_at || "",
            project_id: c.value.project_id || "",
            expected_version: c.task?.updated_at,
            tz_offset_minutes: new Date().getTimezoneOffset(),
          },
        );
        break;
      case "delete":
        await request("tasks/" + c.id, "DELETE");
        break;
      case "restore":
        await request("tasks/" + c.id + "/restore", "POST");
        break;
      case "project":
        await request("projects", "POST", c);
        break;
      case "removeProject":
        await request("projects/" + c.id, "DELETE");
        break;
    }
  },
  getAiSettings: settings,
  async setAiSettings(mode, key) {
    localStorage.setItem(modeName, mode);
    if (key !== null) {
      if (key) localStorage.setItem(keyName, key);
      else localStorage.removeItem(keyName);
    }
    return settings();
  },
  async chat(message, history, tz_offset_minutes) {
    const data = await request(
      "chat",
      "POST",
      { message, history, tz_offset_minutes },
      true,
    );
    return { ...data, snapshot: await snapshot() };
  },
  async confirm(id, selected) {
    const data = await request("chat/confirm", "POST", { id, selected });
    return { ...data, snapshot: await snapshot() };
  },
};
const root = document.getElementById("productivity")!;
async function mount() {
  const [{ user }, initial] = await Promise.all([
    request("auth/me"),
    snapshot(),
  ]);
  document.documentElement.classList.remove("loading-workspace");
  document.documentElement.classList.add("enhanced");
  createRoot(root).render(
    <Workspace
      store={store}
      user={user}
      initial={initial}
      account={() => location.assign("/account")}
      logout={() => {
        const f = document.createElement("form");
        f.action = "/logout";
        f.method = "post";
        document.body.append(f);
        f.submit();
      }}
    />,
  );
}
mount().catch(() => {
  document.documentElement.classList.remove("enhanced", "loading-workspace");
  root.textContent =
    "Không tải được không gian làm việc. Đang dùng giao diện cơ bản.";
});
