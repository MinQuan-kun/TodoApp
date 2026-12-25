import React, { useEffect, useMemo, useRef, useState } from "react";
import { AccountModal } from "@/components/AccountModal";
import { AuthScreen } from "@/components/AuthScreen";
import { RightPanel } from "@/components/RightPanel";
import { Sidebar } from "@/components/Sidebar";
import { isOverdue } from "@/components/TaskItem";
import { TaskWorkspace } from "@/components/TaskWorkspace";
import { api } from "@/lib/tauri";
import type {
  ChatMessage,
  Priority,
  SessionInfo,
  SmartView,
  SortMode,
  Task,
  WorkspaceSnapshot,
} from "@/types/todo";

const INITIAL_GREETING: ChatMessage = {
  role: "model",
  text: "Xin chào! 📝 Hôm nay bạn cần Miku kiểm tra hay thêm/sửa/xoá việc gì không? 🎵",
};

const PRIORITY_WEIGHT: Record<Priority, number> = { high: 0, medium: 1, low: 2 };

export default function App() {
  const [session, setSession] = useState<SessionInfo | null>(null);
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [darkMode, setDarkMode] = useState<boolean>(
    () => localStorage.getItem("todoapp_dark") === "1"
  );

  const [smartView, setSmartView] = useState<SmartView>("all");
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [selectedTag, setSelectedTag] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [sortMode, setSortMode] = useState<SortMode>("newest");
  const [priorityFilter, setPriorityFilter] = useState<Priority | "">("");

  const [selectedTaskId, setSelectedTaskId] = useState<string | null>(null);
  const [rightPanelOpen, setRightPanelOpen] = useState(true);
  const [rightTab, setRightTab] = useState<"detail" | "miku">("detail");
  const [accountOpen, setAccountOpen] = useState(false);
  const [syncing, setSyncing] = useState(false);

  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([INITIAL_GREETING]);
  const [chatThinking, setChatThinking] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const searchInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", darkMode);
    localStorage.setItem("todoapp_dark", darkMode ? "1" : "0");
  }, [darkMode]);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 2600);
  };

  useEffect(() => {
    (async () => {
      try {
        const s = await api.getSession();
        setSession(s);
        if (s.user) {
          const snap = await api.getSnapshot();
          setSnapshot(snap);
          api.syncNow().then(setSnapshot).catch(() => {});
        }
      } catch (err) {
        console.error(err);
      }
    })();

    const unlistenPromise = api.onWorkspaceUpdated((snap) => {
      setSnapshot(snap);
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
      unlistenPromise.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!session?.user) return;
    const key = `todoapp_desktop_chat_${session.user.id}`;
    try {
      const saved = JSON.parse(sessionStorage.getItem(key) || "[]");
      if (Array.isArray(saved) && saved.length > 0) {
        setChatMessages([INITIAL_GREETING, ...saved]);
      } else {
        setChatMessages([INITIAL_GREETING]);
      }
    } catch {
      setChatMessages([INITIAL_GREETING]);
    }
  }, [session?.user?.id]);

  const persistChat = (next: ChatMessage[]) => {
    setChatMessages(next);
    if (session?.user) {
      const key = `todoapp_desktop_chat_${session.user.id}`;
      sessionStorage.setItem(key, JSON.stringify(next.slice(1).slice(-24)));
    }
  };

  const counts = useMemo<Record<SmartView, number>>(() => {
    const tasks = snapshot?.tasks || [];
    const now = new Date();
    const todayKey = `${now.getFullYear()}-${now.getMonth()}-${now.getDate()}`;
    return {
      all: tasks.filter((t) => t.status === "active").length,
      today: tasks.filter((t) => {
        if (t.status !== "active") return false;
        const refDate = new Date(t.due_at || t.created_at);
        return `${refDate.getFullYear()}-${refDate.getMonth()}-${refDate.getDate()}` === todayKey;
      }).length,
      upcoming: tasks.filter(
        (t) => t.status === "active" && t.due_at && new Date(t.due_at).getTime() >= Date.now()
      ).length,
      overdue: tasks.filter((t) => isOverdue(t)).length,
      high: tasks.filter((t) => t.status === "active" && t.priority === "high").length,
      completed: tasks.filter((t) => t.status === "complete").length,
    };
  }, [snapshot]);

  const projectCounts = useMemo<Record<string, number>>(() => {
    const map: Record<string, number> = {};
    for (const t of snapshot?.tasks || []) {
      if (t.status === "active" && t.project_id) {
        map[t.project_id] = (map[t.project_id] || 0) + 1;
      }
    }
    return map;
  }, [snapshot]);

  const allTags = useMemo(() => {
    const set = new Set<string>();
    for (const t of snapshot?.tasks || []) {
      for (const tg of t.tags) set.add(tg);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [snapshot]);

  const visibleTasks = useMemo(() => {
    const tasks = snapshot?.tasks || [];
    const q = search.trim().toLowerCase();
    const now = new Date();
    const todayKey = `${now.getFullYear()}-${now.getMonth()}-${now.getDate()}`;

    const filtered = tasks.filter((t) => {
      if (selectedProjectId && t.project_id !== selectedProjectId) return false;
      if (selectedTag && !t.tags.includes(selectedTag)) return false;
      if (priorityFilter && t.priority !== priorityFilter) return false;
      if (
        q &&
        !t.title.toLowerCase().includes(q) &&
        !t.notes.toLowerCase().includes(q) &&
        !t.tags.some((tg) => tg.toLowerCase().includes(q))
      ) {
        return false;
      }

      if (!selectedProjectId && !selectedTag) {
        switch (smartView) {
          case "completed":
            return t.status === "complete";
          case "overdue":
            return isOverdue(t);
          case "upcoming":
            return (
              t.status === "active" &&
              Boolean(t.due_at && new Date(t.due_at).getTime() >= Date.now())
            );
          case "high":
            return t.status === "active" && t.priority === "high";
          case "today": {
            if (t.status !== "active") return false;
            const d = new Date(t.due_at || t.created_at);
            return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}` === todayKey;
          }
          case "all":
          default:
            return t.status === "active";
        }
      }
      return true;
    });

    return [...filtered].sort((a, b) => {
      if (sortMode === "priority") {
        const diff = PRIORITY_WEIGHT[a.priority] - PRIORITY_WEIGHT[b.priority];
        if (diff !== 0) return diff;
      } else if (sortMode === "due") {
        const da = a.due_at ? new Date(a.due_at).getTime() : Number.MAX_SAFE_INTEGER;
        const db = b.due_at ? new Date(b.due_at).getTime() : Number.MAX_SAFE_INTEGER;
        if (da !== db) return da - db;
      }
      return new Date(b.created_at).getTime() - new Date(a.created_at).getTime();
    });
  }, [snapshot, selectedProjectId, selectedTag, priorityFilter, search, smartView, sortMode]);

  const selectedTask = useMemo(
    () => (snapshot?.tasks || []).find((t) => t.id === selectedTaskId) || null,
    [snapshot, selectedTaskId]
  );

  if (!session) {
    return (
      <div className="h-screen w-screen flex items-center justify-center bg-slate-50 dark:bg-slate-950 text-sm text-slate-500">
        Đang khởi tạo TodoApp Desktop...
      </div>
    );
  }

  if (!session.user) {
    return (
      <AuthScreen
        initialServerUrl={session.server_url}
        onAuthenticated={async (nextSession) => {
          setSession(nextSession);
          const snap = await api.getSnapshot();
          setSnapshot(snap);
        }}
      />
    );
  }

  const heading = selectedProjectId
    ? snapshot?.projects.find((p) => p.id === selectedProjectId)?.name || "Danh mục"
    : selectedTag
    ? `#${selectedTag}`
    : {
        all: "Tất cả công việc đang làm",
        today: "Hôm nay",
        upcoming: "Sắp đến hạn",
        overdue: "Công việc quá hạn",
        high: "Ưu tiên cao",
        completed: "Đã hoàn thành",
      }[smartView];

  const handleToggleTask = async (task: Task) => {
    const nextStatus = task.status === "active" ? "complete" : "active";
    const snap = await api.updateTask({
      id: task.id,
      title: task.title,
      status: nextStatus,
      priority: task.priority,
      dueAt: task.due_at,
      projectId: task.project_id,
      tags: task.tags,
      notes: task.notes,
      subtasks: task.subtasks,
      recurrence: task.recurrence,
      tzOffsetMinutes: new Date().getTimezoneOffset(),
    });
    setSnapshot(snap);
    if (nextStatus === "complete" && task.recurrence !== "none") {
      showToast("Đã hoàn thành & tạo kỳ lặp kế tiếp");
    }
  };

  return (
    <div className="h-screen w-screen flex overflow-hidden bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100 relative">
      {toast && (
        <div className="fixed bottom-4 left-1/2 -translate-x-1/2 z-50 px-4 py-2 rounded-full bg-slate-900 dark:bg-white text-white dark:text-slate-900 text-xs font-medium shadow-lg">
          {toast}
        </div>
      )}

      <Sidebar
        user={session.user}
        smartView={smartView}
        selectedProjectId={selectedProjectId}
        selectedTag={selectedTag}
        projects={snapshot?.projects || []}
        allTags={allTags}
        counts={counts}
        projectCounts={projectCounts}
        syncStatus={
          snapshot?.sync_status || {
            pending_count: 0,
            last_sync_at: null,
            is_online: true,
            last_error: null,
          }
        }
        syncing={syncing}
        darkMode={darkMode}
        onToggleDark={() => setDarkMode((d) => !d)}
        onSelectSmartView={setSmartView}
        onSelectProject={setSelectedProjectId}
        onSelectTag={setSelectedTag}
        onCreateProject={async (name, color) => {
          const snap = await api.createProject(name, color);
          setSnapshot(snap);
          showToast(`Đã tạo danh mục "${name}"`);
        }}
        onDeleteProject={async (id) => {
          const snap = await api.deleteProject(id);
          setSnapshot(snap);
          if (selectedProjectId === id) setSelectedProjectId(null);
          showToast("Đã xoá danh mục");
        }}
        onSyncNow={async () => {
          setSyncing(true);
          try {
            const snap = await api.syncNow();
            setSnapshot(snap);
            showToast(snap.sync_status.is_online ? "Đồng bộ hoàn tất!" : "Đang offline — giữ thay đổi cục bộ");
          } finally {
            setSyncing(false);
          }
        }}
        onOpenAccount={() => setAccountOpen(true)}
        onLogout={async () => {
          await api.logout();
          setSnapshot(null);
          setSession({ ...session, user: null });
        }}
      />

      <TaskWorkspace
        heading={heading}
        tasks={visibleTasks}
        projects={snapshot?.projects || []}
        search={search}
        sortMode={sortMode}
        priorityFilter={priorityFilter}
        selectedTaskId={selectedTaskId}
        rightPanelOpen={rightPanelOpen}
        searchInputRef={searchInputRef}
        onSearchChange={setSearch}
        onSortChange={setSortMode}
        onPriorityFilterChange={setPriorityFilter}
        onToggleRightPanel={() => setRightPanelOpen((v) => !v)}
        onOpenMiku={() => {
          setRightPanelOpen(true);
          setRightTab("miku");
        }}
        onSelectTask={(id) => {
          setSelectedTaskId(id);
          setRightPanelOpen(true);
          setRightTab("detail");
        }}
        onToggleTask={handleToggleTask}
        onToggleSubtask={async (taskId, subtaskId) => {
          const snap = await api.toggleSubtask(taskId, subtaskId);
          setSnapshot(snap);
        }}
        onDeleteTask={async (id) => {
          const snap = await api.deleteTask(id);
          setSnapshot(snap);
          if (selectedTaskId === id) setSelectedTaskId(null);
          showToast("Đã xoá công việc");
        }}
        onClickTag={(tag) => setSelectedTag((prev) => (prev === tag ? null : tag))}
        onCreateTask={async (payload) => {
          const snap = await api.createTask(payload);
          setSnapshot(snap);
          showToast("Đã thêm công việc mới");
        }}
        defaultProjectId={selectedProjectId}
      />

      {rightPanelOpen && (
        <RightPanel
          activeTab={rightTab}
          onChangeTab={setRightTab}
          selectedTask={selectedTask}
          projects={snapshot?.projects || []}
          chatMessages={chatMessages}
          chatThinking={chatThinking}
          onSaveTask={async (payload) => {
            const snap = await api.updateTask(payload);
            setSnapshot(snap);
            showToast("Đã lưu thay đổi");
          }}
          onDeleteTask={async (id) => {
            const snap = await api.deleteTask(id);
            setSnapshot(snap);
            setSelectedTaskId(null);
            showToast("Đã xoá công việc");
          }}
          onSendChat={async (msg) => {
            const withUser: ChatMessage[] = [...chatMessages, { role: "user", text: msg }];
            persistChat(withUser);
            setChatThinking(true);
            try {
              const historyPayload = withUser.slice(1, -1).slice(-4);
              const res = await api.chatWithMiku(
                msg,
                historyPayload,
                new Date().getTimezoneOffset()
              );
              persistChat([...withUser, { role: "model", text: res.reply_text }]);
              setSnapshot(res.snapshot);
            } catch (err) {
              persistChat([
                ...withUser,
                {
                  role: "model",
                  text:
                    typeof err === "string"
                      ? err
                      : "Miku không kết nối được máy chủ rồi... 😿",
                },
              ]);
            } finally {
              setChatThinking(false);
            }
          }}
          onClearChat={() => persistChat([INITIAL_GREETING])}
          onToast={showToast}
        />
      )}

      {accountOpen && (
        <AccountModal
          user={session.user}
          onClose={() => setAccountOpen(false)}
          onToast={showToast}
        />
      )}
    </div>
  );
}
