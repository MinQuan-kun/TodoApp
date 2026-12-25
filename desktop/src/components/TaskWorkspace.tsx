import React, { useState } from "react";
import { ArrowUpDown, ChevronDown, PanelRight, Plus, Search, Sparkles } from "lucide-react";
import type { Priority, Project, Recurrence, SortMode, SubtaskItem, Task } from "@/types/todo";
import { TaskItem } from "./TaskItem";

interface TaskWorkspaceProps {
  heading: string;
  tasks: Task[];
  projects: Project[];
  search: string;
  sortMode: SortMode;
  priorityFilter: Priority | "";
  selectedTaskId: string | null;
  rightPanelOpen: boolean;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  onSearchChange: (val: string) => void;
  onSortChange: (sort: SortMode) => void;
  onPriorityFilterChange: (p: Priority | "") => void;
  onToggleRightPanel: () => void;
  onOpenMiku: () => void;
  onSelectTask: (id: string) => void;
  onToggleTask: (task: Task) => void;
  onToggleSubtask: (taskId: string, subtaskId: string) => void;
  onDeleteTask: (id: string) => void;
  onClickTag: (tag: string) => void;
  onCreateTask: (payload: {
    title: string;
    priority: Priority;
    dueAt: string | null;
    projectId: string | null;
    tags: string[];
    notes: string;
    subtasks: SubtaskItem[];
    recurrence: Recurrence;
  }) => Promise<void>;
  defaultProjectId: string | null;
}

export function localInputToUtcIso(localVal: string): string | null {
  if (!localVal.trim()) return null;
  const d = new Date(localVal);
  if (Number.isNaN(d.getTime())) return null;
  return d.toISOString();
}

export const TaskWorkspace: React.FC<TaskWorkspaceProps> = ({
  heading,
  tasks,
  projects,
  search,
  sortMode,
  priorityFilter,
  selectedTaskId,
  rightPanelOpen,
  searchInputRef,
  onSearchChange,
  onSortChange,
  onPriorityFilterChange,
  onToggleRightPanel,
  onOpenMiku,
  onSelectTask,
  onToggleTask,
  onToggleSubtask,
  onDeleteTask,
  onClickTag,
  onCreateTask,
  defaultProjectId,
}) => {
  const [title, setTitle] = useState("");
  const [priority, setPriority] = useState<Priority>("medium");
  const [dueLocal, setDueLocal] = useState("");
  const [recurrence, setRecurrence] = useState<Recurrence>("none");
  const [projectId, setProjectId] = useState<string>(defaultProjectId || "");
  const [tagsRaw, setTagsRaw] = useState("");
  const [showExtras, setShowExtras] = useState(false);
  const [notes, setNotes] = useState("");
  const [subtasksRaw, setSubtasksRaw] = useState("");

  const projectsMap = new Map(projects.map((p) => [p.id, p]));

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    const tags = tagsRaw
      .split(",")
      .map((s) => s.trim().replace(/^#/, ""))
      .filter(Boolean);
    const subtasks: SubtaskItem[] = subtasksRaw
      .split("\n")
      .map((s) => s.trim())
      .filter(Boolean)
      .map((stTitle) => ({ id: crypto.randomUUID(), title: stTitle, done: false }));

    await onCreateTask({
      title: title.trim(),
      priority,
      dueAt: localInputToUtcIso(dueLocal),
      projectId: projectId || defaultProjectId || null,
      tags,
      notes: notes.trim(),
      subtasks,
      recurrence,
    });
    setTitle("");
    setDueLocal("");
    setTagsRaw("");
    setNotes("");
    setSubtasksRaw("");
    setRecurrence("none");
  };

  return (
    <main className="flex-1 min-w-0 h-full flex flex-col bg-slate-50/70 dark:bg-slate-950">
      {/* Top Toolbar */}
      <header className="px-6 py-4 bg-white/80 dark:bg-slate-900/80 border-b border-slate-200/80 dark:border-slate-800 flex flex-wrap items-center gap-3">
        <div className="mr-auto">
          <h2 className="text-lg font-bold text-slate-800 dark:text-slate-100">{heading}</h2>
          <p className="text-xs text-slate-500 dark:text-slate-400">
            {tasks.length} công việc hiển thị
          </p>
        </div>

        <div className="relative w-56">
          <Search className="size-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            ref={searchInputRef}
            type="search"
            value={search}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder="Tìm kiếm (Ctrl+K)..."
            className="w-full h-9 pl-9 pr-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
          />
        </div>

        <select
          value={priorityFilter}
          onChange={(e) => onPriorityFilterChange(e.target.value as Priority | "")}
          className="h-9 px-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-800 text-xs font-medium text-slate-700 dark:text-slate-200 cursor-pointer"
        >
          <option value="">Mọi ưu tiên</option>
          <option value="high">Cao</option>
          <option value="medium">Trung bình</option>
          <option value="low">Thấp</option>
        </select>

        <div className="inline-flex items-center gap-1 h-9 px-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-800">
          <ArrowUpDown className="size-3.5 text-slate-400" />
          <select
            value={sortMode}
            onChange={(e) => onSortChange(e.target.value as SortMode)}
            className="bg-transparent text-xs font-medium text-slate-700 dark:text-slate-200 focus:outline-none cursor-pointer"
          >
            <option value="newest">Mới nhất</option>
            <option value="due">Hạn chót</option>
            <option value="priority">Độ ưu tiên</option>
          </select>
        </div>

        <button
          type="button"
          onClick={onOpenMiku}
          className="inline-flex items-center gap-1.5 h-9 px-3 rounded-lg bg-teal-500/15 text-teal-700 dark:text-teal-300 text-xs font-semibold hover:bg-teal-500/25 cursor-pointer"
        >
          <Sparkles className="size-3.5" /> Hỏi Miku
        </button>

        <button
          type="button"
          onClick={onToggleRightPanel}
          title={rightPanelOpen ? "Ẩn panel phải" : "Mở panel phải"}
          className="size-9 rounded-lg border border-slate-200 dark:border-slate-700 flex items-center justify-center text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
        >
          <PanelRight className="size-4" />
        </button>
      </header>

      {/* Quick-Add Bar */}
      <div className="px-6 pt-4">
        <form
          onSubmit={handleSubmit}
          className="p-3.5 rounded-xl bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 shadow-sm space-y-2.5"
        >
          <div className="flex gap-2.5">
            <input
              type="text"
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="Thêm nhanh công việc mới..."
              className="flex-1 h-10 px-3.5 rounded-lg bg-slate-50 dark:bg-slate-800 border border-slate-200 dark:border-slate-700 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
            />
            <button
              type="submit"
              className="inline-flex items-center gap-1.5 h-10 px-4 rounded-lg text-white text-sm font-medium shadow-sm hover:opacity-95 cursor-pointer shrink-0"
              style={{
                background: "linear-gradient(135deg, #8b5cf6 0%, #6d28d9 100%)",
              }}
            >
              <Plus className="size-4" /> Thêm
            </button>
          </div>

          <div className="grid grid-cols-2 lg:grid-cols-5 gap-2">
            <select
              value={priority}
              onChange={(e) => setPriority(e.target.value as Priority)}
              className="h-8 px-2.5 rounded-md border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-700 dark:text-slate-200"
            >
              <option value="high">Ưu tiên: Cao 🔴</option>
              <option value="medium">Ưu tiên: Trung bình</option>
              <option value="low">Ưu tiên: Thấp 🟢</option>
            </select>

            <input
              type="datetime-local"
              value={dueLocal}
              onChange={(e) => setDueLocal(e.target.value)}
              className="h-8 px-2.5 rounded-md border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-700 dark:text-slate-200"
            />

            <select
              value={recurrence}
              onChange={(e) => setRecurrence(e.target.value as Recurrence)}
              className="h-8 px-2.5 rounded-md border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-700 dark:text-slate-200"
            >
              <option value="none">Không lặp</option>
              <option value="daily">🔁 Hằng ngày</option>
              <option value="weekly">🔁 Hằng tuần</option>
              <option value="monthly">🔁 Hằng tháng</option>
            </select>

            <select
              value={projectId || defaultProjectId || ""}
              onChange={(e) => setProjectId(e.target.value)}
              className="h-8 px-2.5 rounded-md border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-700 dark:text-slate-200"
            >
              <option value="">Không có danh mục</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>

            <input
              type="text"
              value={tagsRaw}
              onChange={(e) => setTagsRaw(e.target.value)}
              placeholder="Nhãn (vd: work, urgent)"
              className="h-8 px-2.5 rounded-md border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-700 dark:text-slate-200"
            />
          </div>

          <div>
            <button
              type="button"
              onClick={() => setShowExtras((v) => !v)}
              className="inline-flex items-center gap-1 text-[11px] font-medium text-slate-500 hover:text-violet-600 cursor-pointer"
            >
              <ChevronDown
                className={`size-3.5 transition-transform ${showExtras ? "rotate-180" : ""}`}
              />
              {showExtras ? "Ẩn ghi chú & checklist con" : "Thêm ghi chú & checklist con"}
            </button>
            {showExtras && (
              <div className="grid grid-cols-1 md:grid-cols-2 gap-2 pt-2">
                <textarea
                  rows={2}
                  value={notes}
                  onChange={(e) => setNotes(e.target.value)}
                  placeholder="Ghi chú chi tiết..."
                  className="p-2 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100"
                />
                <textarea
                  rows={2}
                  value={subtasksRaw}
                  onChange={(e) => setSubtasksRaw(e.target.value)}
                  placeholder="Checklist con (mỗi dòng 1 bước)..."
                  className="p-2 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100"
                />
              </div>
            )}
          </div>
        </form>
      </div>

      {/* Scrollable Task List */}
      <div className="flex-1 overflow-y-auto px-6 py-4 space-y-2.5 custom-scrollbar">
        {tasks.length === 0 ? (
          <div className="h-64 flex flex-col items-center justify-center text-center border-2 border-dashed border-slate-200 dark:border-slate-800 rounded-2xl p-6">
            <p className="text-sm font-semibold text-slate-600 dark:text-slate-300">
              Không có công việc nào trong mục này
            </p>
            <p className="text-xs text-slate-400 mt-1">
              Thêm công việc ở phía trên hoặc nhờ trợ lý Miku tạo giúp bạn.
            </p>
          </div>
        ) : (
          tasks.map((task) => (
            <TaskItem
              key={task.id}
              task={task}
              project={task.project_id ? projectsMap.get(task.project_id) : undefined}
              selected={selectedTaskId === task.id}
              onSelect={() => onSelectTask(task.id)}
              onToggle={() => onToggleTask(task)}
              onToggleSubtask={(sid) => onToggleSubtask(task.id, sid)}
              onDelete={() => onDeleteTask(task.id)}
              onClickTag={onClickTag}
            />
          ))
        )}
      </div>
    </main>
  );
};
