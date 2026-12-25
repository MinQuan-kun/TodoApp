import React, { useEffect, useRef, useState } from "react";
import {
  CheckCircle2,
  CheckSquare,
  KeyRound,
  Plus,
  RotateCcw,
  Send,
  SlidersHorizontal,
  Sparkles,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { api } from "@/lib/tauri";
import type {
  AiSettings,
  ChatMessage,
  Priority,
  Project,
  Recurrence,
  SubtaskItem,
  Task,
} from "@/types/todo";
import { localInputToUtcIso } from "./TaskWorkspace";

interface RightPanelProps {
  activeTab: "detail" | "miku";
  onChangeTab: (tab: "detail" | "miku") => void;
  selectedTask: Task | null;
  projects: Project[];
  chatMessages: ChatMessage[];
  chatThinking: boolean;
  onSaveTask: (payload: {
    id: string;
    title: string;
    status: "active" | "complete";
    priority: Priority;
    dueAt: string | null;
    projectId: string | null;
    tags: string[];
    notes: string;
    subtasks: SubtaskItem[];
    recurrence: Recurrence;
    tzOffsetMinutes: number;
  }) => Promise<void>;
  onDeleteTask: (id: string) => Promise<void>;
  onSendChat: (message: string) => Promise<void>;
  onClearChat: () => void;
  onToast: (msg: string) => void;
}

function utcIsoToLocalInput(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(
    d.getHours()
  )}:${pad(d.getMinutes())}`;
}

function renderFormattedText(text: string): React.ReactNode {
  const parts = text.split(/(\*\*[^*\n]+\*\*)/g);
  return parts.map((part, idx) => {
    if (part.startsWith("**") && part.endsWith("**")) {
      return (
        <strong key={idx} className="font-bold text-indigo-600 dark:text-indigo-400">
          {part.slice(2, -2)}
        </strong>
      );
    }
    return part;
  });
}

export const RightPanel: React.FC<RightPanelProps> = ({
  activeTab,
  onChangeTab,
  selectedTask,
  projects,
  chatMessages,
  chatThinking,
  onSaveTask,
  onDeleteTask,
  onSendChat,
  onClearChat,
  onToast,
}) => {
  const [title, setTitle] = useState("");
  const [status, setStatus] = useState<"active" | "complete">("active");
  const [priority, setPriority] = useState<Priority>("medium");
  const [dueLocal, setDueLocal] = useState("");
  const [recurrence, setRecurrence] = useState<Recurrence>("none");
  const [projectId, setProjectId] = useState("");
  const [tagsRaw, setTagsRaw] = useState("");
  const [notes, setNotes] = useState("");
  const [subtasks, setSubtasks] = useState<SubtaskItem[]>([]);
  const [newSubTitle, setNewSubTitle] = useState("");

  const [chatInput, setChatInput] = useState("");
  const [aiSettings, setAiSettings] = useState<AiSettings>({
    mode: "system",
    has_custom_key: false,
    masked_key: "",
  });
  const [showKeyConfig, setShowKeyConfig] = useState(false);
  const [customKeyInput, setCustomKeyInput] = useState("");
  const chatEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    api.getAiSettings().then(setAiSettings).catch(() => {});
  }, []);

  useEffect(() => {
    if (selectedTask) {
      setTitle(selectedTask.title);
      setStatus(selectedTask.status);
      setPriority(selectedTask.priority);
      setDueLocal(utcIsoToLocalInput(selectedTask.due_at));
      setRecurrence(selectedTask.recurrence || "none");
      setProjectId(selectedTask.project_id || "");
      setTagsRaw(selectedTask.tags.join(", "));
      setNotes(selectedTask.notes || "");
      setSubtasks(selectedTask.subtasks || []);
      setNewSubTitle("");
    }
  }, [selectedTask]);

  useEffect(() => {
    if (activeTab === "miku") {
      chatEndRef.current?.scrollIntoView({ behavior: "smooth" });
    }
  }, [chatMessages, activeTab, chatThinking]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedTask || !title.trim()) return;
    const tags = tagsRaw
      .split(",")
      .map((s) => s.trim().replace(/^#/, ""))
      .filter(Boolean);
    await onSaveTask({
      id: selectedTask.id,
      title: title.trim(),
      status,
      priority,
      dueAt: localInputToUtcIso(dueLocal),
      projectId: projectId || null,
      tags,
      notes,
      subtasks,
      recurrence,
      tzOffsetMinutes: new Date().getTimezoneOffset(),
    });
  };

  const addSubtaskItem = () => {
    const t = newSubTitle.trim();
    if (!t) return;
    setSubtasks((prev) => [
      ...prev,
      { id: crypto.randomUUID(), title: t, done: false },
    ]);
    setNewSubTitle("");
  };

  const handleSwitchMode = async (mode: "system" | "custom") => {
    try {
      const next = await api.setAiSettings(mode, null);
      setAiSettings(next);
    } catch (err) {
      onToast(typeof err === "string" ? err : "Không thể đổi chế độ AI.");
    }
  };

  const handleSaveCustomKey = async () => {
    const trimmed = customKeyInput.trim();
    if (!trimmed) {
      onToast("Vui lòng nhập Gemini API Token.");
      return;
    }
    try {
      const next = await api.setAiSettings("custom", trimmed);
      setAiSettings(next);
      setCustomKeyInput("");
      onToast("Đã lưu Gemini Token cá nhân trên máy.");
    } catch (err) {
      onToast(typeof err === "string" ? err : "Token không hợp lệ.");
    }
  };

  const handleClearCustomKey = async () => {
    try {
      const next = await api.setAiSettings("system", "");
      setAiSettings(next);
      setCustomKeyInput("");
      onToast("Đã xoá key cá nhân, dùng lại Miku hệ thống.");
    } catch (err) {
      onToast(typeof err === "string" ? err : "Không thể xoá token.");
    }
  };

  const handleChatSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = chatInput.trim();
    if (!trimmed || chatThinking) return;
    if (aiSettings.mode === "custom" && !aiSettings.has_custom_key) {
      setShowKeyConfig(true);
      onToast("Bạn đang chọn Key cá nhân — hãy nhập & lưu Gemini Token trước nhé!");
      return;
    }
    setChatInput("");
    await onSendChat(trimmed);
  };

  return (
    <aside className="w-84 xl:w-96 shrink-0 h-full bg-white/90 dark:bg-slate-900 border-l border-slate-200/80 dark:border-slate-800 flex flex-col">
      {/* Tabs */}
      <div className="p-2 border-b border-slate-200/70 dark:border-slate-800 grid grid-cols-2 gap-1.5 bg-slate-50/70 dark:bg-slate-950/50">
        <button
          type="button"
          onClick={() => onChangeTab("detail")}
          className={`h-9 rounded-lg text-xs font-semibold inline-flex items-center justify-center gap-1.5 transition cursor-pointer ${
            activeTab === "detail"
              ? "bg-white dark:bg-slate-800 text-violet-700 dark:text-violet-300 shadow-xs"
              : "text-slate-500 hover:text-slate-700 dark:text-slate-400"
          }`}
        >
          <SlidersHorizontal className="size-3.5" /> Chi tiết
        </button>

        <button
          type="button"
          onClick={() => onChangeTab("miku")}
          className={`h-9 rounded-lg text-xs font-semibold inline-flex items-center justify-center gap-1.5 transition cursor-pointer ${
            activeTab === "miku"
              ? "bg-white dark:bg-slate-800 text-teal-600 dark:text-teal-400 shadow-xs"
              : "text-slate-500 hover:text-slate-700 dark:text-slate-400"
          }`}
        >
          <Sparkles className="size-3.5" /> Trợ lý Miku
        </button>
      </div>

      {/* Tab Content */}
      {activeTab === "detail" ? (
        selectedTask ? (
          <form
            onSubmit={handleSave}
            className="flex-1 overflow-y-auto p-5 space-y-4 custom-scrollbar"
          >
            <div className="flex items-center justify-between">
              <button
                type="button"
                onClick={() =>
                  setStatus((s) => (s === "active" ? "complete" : "active"))
                }
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold cursor-pointer ${
                  status === "complete"
                    ? "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300"
                    : "bg-slate-100 text-slate-700 dark:bg-slate-800 dark:text-slate-300"
                }`}
              >
                <CheckCircle2 className="size-3.5" />
                {status === "complete" ? "Đã hoàn thành" : "Đang làm"}
              </button>

              <button
                type="button"
                onClick={() => onDeleteTask(selectedTask.id)}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs text-red-600 hover:bg-red-50 dark:hover:bg-red-950/40 cursor-pointer"
              >
                <Trash2 className="size-3.5" /> Xoá
              </button>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-slate-500">Tiêu đề</label>
              <textarea
                rows={2}
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                className="w-full p-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-slate-500">Ghi chú chi tiết</label>
              <textarea
                rows={3}
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="Ghi chú, link tài liệu, mô tả..."
                className="w-full p-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
              />
            </div>

            {/* Subtasks Checklist */}
            <div className="space-y-2">
              <label className="text-xs font-semibold text-slate-500">
                Checklist con ({subtasks.filter((s) => s.done).length}/{subtasks.length})
              </label>
              <div className="space-y-1.5">
                {subtasks.map((st, idx) => (
                  <div key={st.id} className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() =>
                        setSubtasks((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, done: !item.done } : item
                          )
                        )
                      }
                      className="text-slate-400 hover:text-violet-600 cursor-pointer shrink-0"
                    >
                      {st.done ? (
                        <CheckSquare className="size-4 text-emerald-500" />
                      ) : (
                        <Square className="size-4" />
                      )}
                    </button>
                    <input
                      type="text"
                      value={st.title}
                      onChange={(e) =>
                        setSubtasks((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, title: e.target.value } : item
                          )
                        )
                      }
                      className={`flex-1 h-7 px-2 rounded border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs ${
                        st.done ? "line-through text-slate-400" : ""
                      }`}
                    />
                    <button
                      type="button"
                      onClick={() =>
                        setSubtasks((prev) => prev.filter((_, i) => i !== idx))
                      }
                      className="p-1 text-slate-400 hover:text-red-500 cursor-pointer"
                    >
                      <X className="size-3.5" />
                    </button>
                  </div>
                ))}
              </div>
              <div className="flex gap-1.5">
                <input
                  type="text"
                  value={newSubTitle}
                  onChange={(e) => setNewSubTitle(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      addSubtaskItem();
                    }
                  }}
                  placeholder="Thêm bước con..."
                  className="flex-1 h-8 px-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs"
                />
                <button
                  type="button"
                  onClick={addSubtaskItem}
                  className="h-8 px-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-800 text-xs font-medium hover:bg-slate-100 cursor-pointer"
                >
                  <Plus className="size-3.5" />
                </button>
              </div>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-slate-500">Độ ưu tiên</label>
              <div className="grid grid-cols-3 gap-1.5">
                {(["high", "medium", "low"] as Priority[]).map((p) => (
                  <button
                    key={p}
                    type="button"
                    onClick={() => setPriority(p)}
                    className={`h-8 rounded-lg text-xs font-medium border cursor-pointer transition ${
                      priority === p
                        ? "border-violet-500 bg-violet-500/15 text-violet-700 dark:text-violet-300"
                        : "border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-400"
                    }`}
                  >
                    {p === "high" ? "Cao" : p === "medium" ? "Trung bình" : "Thấp"}
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <label className="text-xs font-semibold text-slate-500">Hạn chót</label>
                  {dueLocal && (
                    <button
                      type="button"
                      onClick={() => setDueLocal("")}
                      className="text-[11px] text-slate-400 hover:text-red-500 cursor-pointer"
                    >
                      Xoá
                    </button>
                  )}
                </div>
                <input
                  type="datetime-local"
                  value={dueLocal}
                  onChange={(e) => setDueLocal(e.target.value)}
                  className="w-full h-9 px-2 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100"
                />
              </div>

              <div className="space-y-1">
                <label className="text-xs font-semibold text-slate-500">Lặp lại</label>
                <select
                  value={recurrence}
                  onChange={(e) => setRecurrence(e.target.value as Recurrence)}
                  className="w-full h-9 px-2.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100"
                >
                  <option value="none">Không lặp</option>
                  <option value="daily">Hằng ngày</option>
                  <option value="weekly">Hằng tuần</option>
                  <option value="monthly">Hằng tháng</option>
                </select>
              </div>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-slate-500">Danh mục</label>
              <select
                value={projectId}
                onChange={(e) => setProjectId(e.target.value)}
                className="w-full h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100"
              >
                <option value="">Không có danh mục</option>
                {projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-semibold text-slate-500">
                Nhãn (phẩy ngăn cách)
              </label>
              <input
                type="text"
                value={tagsRaw}
                onChange={(e) => setTagsRaw(e.target.value)}
                placeholder="vd: work, urgent"
                className="w-full h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100"
              />
            </div>

            <div className="pt-1 text-[11px] text-slate-400 space-y-0.5">
              <p>Tạo lúc: {new Date(selectedTask.created_at).toLocaleString("vi-VN")}</p>
              <p>Cập nhật: {new Date(selectedTask.updated_at).toLocaleString("vi-VN")}</p>
            </div>

            <button
              type="submit"
              className="w-full h-10 rounded-lg text-white text-xs font-semibold shadow-sm hover:opacity-95 cursor-pointer"
              style={{
                background: "linear-gradient(135deg, #8b5cf6 0%, #6d28d9 100%)",
              }}
            >
              Lưu thay đổi
            </button>
          </form>
        ) : (
          <div className="flex-1 flex flex-col items-center justify-center p-6 text-center text-slate-400">
            <SlidersHorizontal className="size-8 mb-2 opacity-50" />
            <p className="text-sm font-medium text-slate-600 dark:text-slate-300">
              Chưa chọn công việc
            </p>
            <p className="text-xs mt-1">
              Click vào một công việc để chỉnh sửa ghi chú, checklist, lặp lại, hạn chót và nhãn.
            </p>
          </div>
        )
      ) : (
        <div className="flex-1 flex flex-col min-h-0">
          <div className="px-4 py-2.5 bg-gradient-to-r from-teal-500 to-cyan-500 text-white flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 min-w-0">
              <img
                src="/img/miku.gif"
                alt="Miku"
                className="size-7 rounded-full object-cover bg-white/20 shrink-0"
              />
              <div className="min-w-0">
                <p className="text-xs font-bold truncate">Thư ký Miku AI</p>
                <p className="text-[10px] opacity-90 truncate">
                  {aiSettings.mode === "custom" && aiSettings.has_custom_key
                    ? `Key cá nhân (${aiSettings.masked_key})`
                    : "Dùng Key hệ thống"}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-1 shrink-0">
              <button
                type="button"
                onClick={() => setShowKeyConfig((v) => !v)}
                title="Chọn nguồn Gemini API Key"
                className={`px-2 py-1 rounded-lg text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer transition ${
                  showKeyConfig || aiSettings.mode === "custom"
                    ? "bg-white text-teal-700"
                    : "hover:bg-white/20 text-white"
                }`}
              >
                <KeyRound className="size-3" /> Key
              </button>
              <button
                type="button"
                onClick={onClearChat}
                title="Làm mới hội thoại"
                className="p-1.5 rounded-lg hover:bg-white/20 cursor-pointer"
              >
                <RotateCcw className="size-3.5" />
              </button>
            </div>
          </div>

          {showKeyConfig && (
            <div className="p-3 bg-teal-50/80 dark:bg-slate-800/90 border-b border-teal-100 dark:border-slate-700 space-y-2 text-xs">
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  onClick={() => handleSwitchMode("system")}
                  className={`py-1.5 rounded-lg font-semibold border cursor-pointer ${
                    aiSettings.mode === "system"
                      ? "bg-teal-500 text-white border-teal-500"
                      : "bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-300"
                  }`}
                >
                  Miku hệ thống
                </button>
                <button
                  type="button"
                  onClick={() => handleSwitchMode("custom")}
                  className={`py-1.5 rounded-lg font-semibold border cursor-pointer ${
                    aiSettings.mode === "custom"
                      ? "bg-teal-500 text-white border-teal-500"
                      : "bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-300"
                  }`}
                >
                  Key cá nhân
                </button>
              </div>
              {aiSettings.mode === "custom" && (
                <div className="space-y-1.5">
                  <div className="flex gap-1.5">
                    <input
                      type="password"
                      value={customKeyInput}
                      onChange={(e) => setCustomKeyInput(e.target.value)}
                      placeholder={
                        aiSettings.has_custom_key
                          ? `Đang dùng: ${aiSettings.masked_key} (nhập để đổi)`
                          : "Dán Gemini API Token (AIza...)"
                      }
                      className="flex-1 h-8 px-2.5 rounded-lg border border-teal-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs"
                    />
                    <button
                      type="button"
                      onClick={handleSaveCustomKey}
                      className="px-2.5 h-8 rounded-lg bg-teal-600 text-white font-semibold hover:bg-teal-700 cursor-pointer"
                    >
                      Lưu
                    </button>
                    {aiSettings.has_custom_key && (
                      <button
                        type="button"
                        onClick={handleClearCustomKey}
                        className="px-2 h-8 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-600 dark:text-slate-300 cursor-pointer"
                      >
                        Xoá
                      </button>
                    )}
                  </div>
                </div>
              )}
            </div>
          )}

          <div className="flex-1 overflow-y-auto p-3.5 space-y-3 bg-teal-50/30 dark:bg-slate-950/60 custom-scrollbar">
            {chatMessages.map((m, idx) => (
              <div
                key={idx}
                className={`flex ${m.role === "user" ? "justify-end" : "justify-start"}`}
              >
                <div
                  className={`max-w-[88%] p-3 text-xs leading-relaxed rounded-xl shadow-xs whitespace-pre-wrap ${
                    m.role === "user"
                      ? "bg-teal-500 text-white rounded-tr-none"
                      : "bg-white dark:bg-slate-800 text-slate-800 dark:text-slate-100 border border-teal-100 dark:border-slate-700 rounded-tl-none"
                  }`}
                >
                  {m.role === "model" ? renderFormattedText(m.text) : m.text}
                </div>
              </div>
            ))}
            {chatThinking && (
              <div className="flex justify-start">
                <div className="bg-white dark:bg-slate-800 text-teal-600 dark:text-teal-400 p-2.5 text-xs rounded-xl border border-teal-100 dark:border-slate-700">
                  Miku đang xử lý... 📂
                </div>
              </div>
            )}
            <div ref={chatEndRef} />
          </div>

          <form
            onSubmit={handleChatSubmit}
            className="p-3 border-t border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 space-y-1.5"
          >
            <div className="flex gap-2">
              <input
                type="text"
                maxLength={500}
                value={chatInput}
                onChange={(e) => setChatInput(e.target.value)}
                placeholder="Nhắn Miku tạo/sửa/xoá việc..."
                className="flex-1 h-9 px-3 rounded-full bg-slate-100 dark:bg-slate-800 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-teal-400"
              />
              <button
                type="submit"
                disabled={chatThinking || !chatInput.trim()}
                className="size-9 rounded-full bg-teal-500 hover:bg-teal-600 text-white flex items-center justify-center cursor-pointer disabled:opacity-50 shrink-0"
              >
                <Send className="size-4" />
              </button>
            </div>
            {chatInput.length > 400 && (
              <p className="text-[10px] text-right text-slate-400">
                {chatInput.length}/500 ký tự
              </p>
            )}
          </form>
        </div>
      )}
    </aside>
  );
};
