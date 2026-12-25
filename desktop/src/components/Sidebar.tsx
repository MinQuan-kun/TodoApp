import React, { useState } from "react";
import {
  AlertTriangle,
  CalendarClock,
  CheckCircle2,
  Cloud,
  CloudOff,
  Flame,
  FolderPlus,
  Inbox,
  KeyRound,
  LogOut,
  Moon,
  RefreshCw,
  Sun,
  SunMedium,
  Tag,
  Trash2,
} from "lucide-react";
import type { AuthUser, Project, SmartView, SyncStatus } from "@/types/todo";

interface SidebarProps {
  user: AuthUser;
  smartView: SmartView;
  selectedProjectId: string | null;
  selectedTag: string | null;
  projects: Project[];
  allTags: string[];
  counts: Record<SmartView, number>;
  projectCounts: Record<string, number>;
  syncStatus: SyncStatus;
  syncing: boolean;
  darkMode: boolean;
  onToggleDark: () => void;
  onSelectSmartView: (view: SmartView) => void;
  onSelectProject: (projectId: string | null) => void;
  onSelectTag: (tag: string | null) => void;
  onCreateProject: (name: string, color: string) => Promise<void>;
  onDeleteProject: (id: string) => Promise<void>;
  onSyncNow: () => Promise<void>;
  onOpenAccount: () => void;
  onLogout: () => Promise<void>;
}

const PRESET_COLORS = ["#8b5cf6", "#14b8a6", "#f59e0b", "#ef4444", "#3b82f6", "#ec4899"];

export const Sidebar: React.FC<SidebarProps> = ({
  user,
  smartView,
  selectedProjectId,
  selectedTag,
  projects,
  allTags,
  counts,
  projectCounts,
  syncStatus,
  syncing,
  darkMode,
  onToggleDark,
  onSelectSmartView,
  onSelectProject,
  onSelectTag,
  onCreateProject,
  onDeleteProject,
  onSyncNow,
  onOpenAccount,
  onLogout,
}) => {
  const [addingProj, setAddingProj] = useState(false);
  const [newProjName, setNewProjName] = useState("");
  const [newProjColor, setNewProjColor] = useState("#8b5cf6");

  const handleAddProject = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjName.trim()) return;
    await onCreateProject(newProjName.trim(), newProjColor);
    setNewProjName("");
    setAddingProj(false);
  };

  const navItems: {
    id: SmartView;
    label: string;
    icon: React.ReactNode;
    badgeTone?: string;
  }[] = [
    { id: "all", label: "Tất cả", icon: <Inbox className="size-4" /> },
    { id: "today", label: "Hôm nay", icon: <SunMedium className="size-4 text-amber-500" /> },
    { id: "upcoming", label: "Sắp tới", icon: <CalendarClock className="size-4 text-sky-500" /> },
    {
      id: "overdue",
      label: "Quá hạn",
      icon: <AlertTriangle className="size-4 text-red-500" />,
      badgeTone: "bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300",
    },
    { id: "high", label: "Ưu tiên cao", icon: <Flame className="size-4 text-orange-500" /> },
    { id: "completed", label: "Hoàn thành", icon: <CheckCircle2 className="size-4 text-emerald-500" /> },
  ];

  return (
    <aside className="w-64 shrink-0 h-full bg-white/85 dark:bg-slate-900/90 border-r border-slate-200/80 dark:border-slate-800 flex flex-col">
      {/* App Header */}
      <div className="p-4 flex items-center justify-between border-b border-slate-200/70 dark:border-slate-800">
        <div className="flex items-center gap-2.5 min-w-0">
          <img src="/img/miku-icon.png" alt="TodoApp" className="size-8 rounded-full shadow-sm shrink-0" />
          <div className="min-w-0">
            <h1 className="font-bold text-sm text-slate-800 dark:text-slate-100 truncate">
              TodoApp Desktop
            </h1>
            <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
              {user.username}
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={onToggleDark}
          title={darkMode ? "Chế độ sáng" : "Chế độ tối"}
          className="size-8 rounded-lg flex items-center justify-center text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800 dark:text-slate-300 cursor-pointer"
        >
          {darkMode ? <Sun className="size-4" /> : <Moon className="size-4" />}
        </button>
      </div>

      {/* Scrollable Nav */}
      <div className="flex-1 overflow-y-auto p-3 space-y-5 custom-scrollbar">
        {/* Smart Views */}
        <div className="space-y-1">
          <p className="px-2.5 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            Tổng quan
          </p>
          {navItems.map((item) => {
            const active = !selectedProjectId && !selectedTag && smartView === item.id;
            const count = counts[item.id] ?? 0;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  onSelectProject(null);
                  onSelectTag(null);
                  onSelectSmartView(item.id);
                }}
                className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-sm font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-violet-500/15 text-violet-700 dark:text-violet-300"
                    : "text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  {item.icon}
                  {item.label}
                </span>
                {count > 0 && (
                  <span
                    className={`px-2 py-0.5 rounded-full text-[11px] font-semibold ${
                      item.badgeTone ||
                      "bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300"
                    }`}
                  >
                    {count}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        {/* Projects */}
        <div className="space-y-1.5">
          <div className="px-2.5 flex items-center justify-between">
            <p className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              Danh mục
            </p>
            <button
              type="button"
              onClick={() => setAddingProj((v) => !v)}
              title="Thêm danh mục"
              className="text-slate-400 hover:text-violet-600 dark:hover:text-violet-400 cursor-pointer"
            >
              <FolderPlus className="size-4" />
            </button>
          </div>

          {addingProj && (
            <form
              onSubmit={handleAddProject}
              className="p-2.5 rounded-lg bg-slate-50 dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 space-y-2"
            >
              <input
                type="text"
                autoFocus
                value={newProjName}
                onChange={(e) => setNewProjName(e.target.value)}
                placeholder="Tên danh mục..."
                className="w-full h-8 px-2.5 rounded border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
              />
              <div className="flex items-center justify-between">
                <div className="flex gap-1">
                  {PRESET_COLORS.map((c) => (
                    <button
                      key={c}
                      type="button"
                      onClick={() => setNewProjColor(c)}
                      className={`size-4 rounded-full cursor-pointer ${
                        newProjColor === c ? "ring-2 ring-offset-1 ring-slate-500" : ""
                      }`}
                      style={{ backgroundColor: c }}
                    />
                  ))}
                </div>
                <button
                  type="submit"
                  className="px-2.5 py-1 rounded bg-violet-600 text-white text-xs font-medium cursor-pointer"
                >
                  Lưu
                </button>
              </div>
            </form>
          )}

          {projects.length === 0 ? (
            <p className="px-2.5 text-xs text-slate-400 italic">Chưa có danh mục</p>
          ) : (
            projects.map((proj) => {
              const active = selectedProjectId === proj.id;
              const pCount = projectCounts[proj.id] ?? 0;
              return (
                <div
                  key={proj.id}
                  className={`group flex items-center justify-between px-2.5 py-1.5 rounded-lg text-sm transition-colors ${
                    active
                      ? "bg-violet-500/15 text-violet-700 dark:text-violet-300 font-medium"
                      : "text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => {
                      onSelectTag(null);
                      onSelectProject(active ? null : proj.id);
                    }}
                    className="flex-1 flex items-center gap-2.5 min-w-0 text-left cursor-pointer"
                  >
                    <span
                      className="size-2.5 rounded-full shrink-0"
                      style={{ backgroundColor: proj.color }}
                    />
                    <span className="truncate">{proj.name}</span>
                  </button>
                  <div className="flex items-center gap-1.5">
                    {pCount > 0 && (
                      <span className="text-[11px] text-slate-400">{pCount}</span>
                    )}
                    <button
                      type="button"
                      aria-label="Xoá danh mục"
                      onClick={() => onDeleteProject(proj.id)}
                      className="opacity-0 group-hover:opacity-100 text-slate-400 hover:text-red-500 cursor-pointer"
                    >
                      <Trash2 className="size-3.5" />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Tags */}
        {allTags.length > 0 && (
          <div className="space-y-2">
            <p className="px-2.5 text-[11px] font-semibold uppercase tracking-wider text-slate-400 flex items-center gap-1.5">
              <Tag className="size-3" /> Nhãn
            </p>
            <div className="px-1.5 flex flex-wrap gap-1.5">
              {allTags.map((tag) => {
                const active = selectedTag === tag;
                return (
                  <button
                    key={tag}
                    type="button"
                    onClick={() => onSelectTag(active ? null : tag)}
                    className={`px-2 py-0.5 rounded-md text-xs border transition-colors cursor-pointer ${
                      active
                        ? "bg-teal-500 text-white border-teal-500"
                        : "bg-slate-50 dark:bg-slate-800 border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-300 hover:border-teal-400"
                    }`}
                  >
                    #{tag}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>

      {/* Sync Status & Account Footer */}
      <div className="p-3 border-t border-slate-200/70 dark:border-slate-800 space-y-2.5 bg-slate-50/70 dark:bg-slate-900">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5 min-w-0 text-xs">
            {syncStatus.is_online ? (
              <Cloud className="size-3.5 text-emerald-500 shrink-0" />
            ) : (
              <CloudOff className="size-3.5 text-amber-500 shrink-0" />
            )}
            <span
              title={syncStatus.last_error || undefined}
              className="truncate text-slate-600 dark:text-slate-300"
            >
              {syncStatus.pending_count > 0
                ? `Chờ đồng bộ (${syncStatus.pending_count})`
                : syncStatus.is_online
                ? "Đã đồng bộ"
                : "Đang Offline"}
            </span>
          </div>
          <button
            type="button"
            onClick={onSyncNow}
            disabled={syncing}
            title="Đồng bộ ngay"
            className="size-7 rounded-md flex items-center justify-center text-slate-500 hover:bg-slate-200/70 dark:hover:bg-slate-800 cursor-pointer disabled:opacity-50"
          >
            <RefreshCw className={`size-3.5 ${syncing ? "animate-spin text-violet-500" : ""}`} />
          </button>
        </div>

        <div className="grid grid-cols-2 gap-1.5">
          <button
            type="button"
            onClick={onOpenAccount}
            className="h-8 rounded-lg flex items-center justify-center gap-1.5 text-xs font-medium text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-slate-800 transition-colors cursor-pointer"
          >
            <KeyRound className="size-3.5" /> Bảo mật
          </button>
          <button
            type="button"
            onClick={onLogout}
            className="h-8 rounded-lg flex items-center justify-center gap-1.5 text-xs font-medium text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-950/50 transition-colors cursor-pointer"
          >
            <LogOut className="size-3.5" /> Đăng xuất
          </button>
        </div>
      </div>
    </aside>
  );
};
