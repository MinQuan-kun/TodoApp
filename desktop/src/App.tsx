import { useState, useEffect } from "react";
import { AuthScreen } from "./components/AuthScreen";
import { AccountModal } from "./components/AccountModal";
import { MaintenanceControls } from "./components/Maintenance";
import { api } from "./lib/tauri";
import type { SessionInfo } from "./types/todo";
import Workspace from "./productivity/Workspace";
import type { Store } from "./productivity/model";
import "./productivity/theme.css";
const store: Store = {
  load: api.getSnapshot,
  listen: api.onWorkspaceUpdated,
  sync: api.syncNow,
  chat: api.chatWithMiku,
  confirm: api.confirmMiku,
  getAiSettings: api.getAiSettings,
  setAiSettings: api.setAiSettings,
  async batch(changes) {
    await api.changeTasks(
      changes.map((c) => {
        if (c.kind === "delete") return { kind: "delete", id: c.id };
        if (c.kind === "save" && c.task)
          return { kind: "save", task: { ...c.task, ...c.value } };
        throw new Error("Thao tác hàng loạt không hợp lệ.");
      }),
    );
  },
  async change(c) {
    switch (c.kind) {
      case "save": {
        const {
          title,
          priority,
          due_at: dueAt,
          project_id: projectId,
          tags,
          notes,
          subtasks,
          recurrence,
          status,
        } = c.value;
        const fields = {
          title,
          priority,
          dueAt,
          projectId,
          tags,
          notes,
          subtasks,
          recurrence,
        };
        if (c.task)
          await api.updateTask({
            ...fields,
            id: c.task.id,
            status,
            tzOffsetMinutes: new Date().getTimezoneOffset(),
          });
        else await api.createTask(fields);
        break;
      }
      case "delete":
        await api.deleteTask(c.id);
        break;
      case "restore":
        await api.restoreTask(c.id);
        break;
      case "project":
        await api.createProject(c.name, c.color);
        break;
      case "removeProject":
        await api.deleteProject(c.id);
        break;
    }
  },
};
export default function App() {
  const [session, set] = useState<SessionInfo>(),
    [account, show] = useState(false),
    [notice, say] = useState("");
  useEffect(() => {
    document.documentElement.classList.toggle(
      "dark",
      localStorage.getItem("todoapp_dark") === "1",
    );
    api
      .getSession()
      .then(set)
      .catch((e) => say(String(e)));
  }, []);
  useEffect(() => {
    if (!account) return;
    const close = (e: KeyboardEvent) => {
      if (e.key === "Escape") show(false);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [account]);
  if (!session) return <p>{notice || "Đang mở Miku Todo…"}</p>;
  if (!session.user)
    return (
      <AuthScreen initialServerUrl={session.server_url} onAuthenticated={set} />
    );
  return (
    <>
      <Workspace
        key={session.user.id}
        user={session.user}
        store={store}
        maintenance={<MaintenanceControls />}
        account={() => show(true)}
        logout={async () => {
          await api.logout();
          set(await api.getSession());
        }}
      />
      {account && (
        <AccountModal
          user={session.user}
          onClose={() => show(false)}
          onToast={(m) => {
            say(m);
            setTimeout(() => say(""), 3000);
          }}
        />
      )}
      {notice && <div className="mt-toast">{notice}</div>}
    </>
  );
}
