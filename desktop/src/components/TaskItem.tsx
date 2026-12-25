import React from "react";
import {
  CheckCircle2,
  CheckSquare,
  Circle,
  Clock,
  FileText,
  Repeat,
  Square,
  Trash2,
} from "lucide-react";
import type { Project, Task } from "@/types/todo";

interface TaskItemProps {
  task: Task;
  project?: Project;
  selected: boolean;
  onSelect: () => void;
  onToggle: () => void;
  onToggleSubtask: (subtaskId: string) => void;
  onDelete: () => void;
  onClickTag: (tag: string) => void;
}

export function isOverdue(task: Task): boolean {
  if (task.status === "complete" || !task.due_at) return false;
  return new Date(task.due_at).getTime() < Date.now();
}

const RECURRENCE_LABELS: Record<string, string> = {
  daily: "Hằng ngày",
  weekly: "Hằng tuần",
  monthly: "Hằng tháng",
};

export const TaskItem: React.FC<TaskItemProps> = ({
  task,
  project,
  selected,
  onSelect,
  onToggle,
  onToggleSubtask,
  onDelete,
  onClickTag,
}) => {
  const complete = task.status === "complete";
  const overdue = isOverdue(task);
  const doneSubs = task.subtasks.filter((s) => s.done).length;
  const totalSubs = task.subtasks.length;
  const recLabel = RECURRENCE_LABELS[task.recurrence];

  const stripeColor =
    task.priority === "high"
      ? "bg-red-500"
      : task.priority === "low"
      ? "bg-emerald-500"
      : "bg-violet-500";

  const prioBadge =
    task.priority === "high"
      ? "bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300"
      : task.priority === "low"
      ? "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300"
      : "bg-violet-100 text-violet-700 dark:bg-violet-950 dark:text-violet-300";

  const prioLabel =
    task.priority === "high" ? "Cao" : task.priority === "low" ? "Thấp" : "Trung bình";

  return (
    <div
      onClick={onSelect}
      className={`group relative overflow-hidden rounded-xl border transition-all cursor-pointer flex items-start gap-3 p-3.5 pl-4 ${
        selected
          ? "bg-violet-50/80 dark:bg-violet-950/30 border-violet-300 dark:border-violet-700 shadow-sm"
          : "bg-white dark:bg-slate-900 border-slate-200/80 dark:border-slate-800 hover:border-violet-200 dark:hover:border-slate-700"
      } ${complete ? "opacity-70" : ""}`}
    >
      <div className={`absolute left-0 top-0 bottom-0 w-1 ${stripeColor}`} />

      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
          onToggle();
        }}
        className={`mt-0.5 shrink-0 cursor-pointer transition-colors ${
          complete
            ? "text-emerald-500 hover:text-emerald-600"
            : "text-slate-400 hover:text-violet-600"
        }`}
      >
        {complete ? <CheckCircle2 className="size-5" /> : <Circle className="size-5" />}
      </button>

      <div className="flex-1 min-w-0 space-y-1.5">
        <p
          className={`text-sm font-medium break-words ${
            complete
              ? "line-through text-slate-400 dark:text-slate-500"
              : "text-slate-800 dark:text-slate-100"
          }`}
        >
          {task.title}
        </p>

        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <span className={`px-2 py-0.5 rounded-full font-medium ${prioBadge}`}>
            {prioLabel}
          </span>

          {project && (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-300 font-medium">
              <span
                className="size-2 rounded-full"
                style={{ backgroundColor: project.color }}
              />
              {project.name}
            </span>
          )}

          {task.due_at && (
            <span
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full font-medium ${
                overdue
                  ? "bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300"
                  : "bg-sky-50 text-sky-700 dark:bg-sky-950 dark:text-sky-300"
              }`}
            >
              <Clock className="size-3" />
              {new Date(task.due_at).toLocaleString("vi-VN", {
                day: "2-digit",
                month: "2-digit",
                hour: "2-digit",
                minute: "2-digit",
              })}
              {overdue && " • Quá hạn"}
            </span>
          )}

          {recLabel && (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full font-medium bg-indigo-50 text-indigo-700 dark:bg-indigo-950 dark:text-indigo-300">
              <Repeat className="size-3" />
              {recLabel}
            </span>
          )}

          {totalSubs > 0 && (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full font-medium bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300">
              <CheckSquare className="size-3" />
              {doneSubs}/{totalSubs}
            </span>
          )}

          {task.notes && (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400">
              <FileText className="size-3" /> Ghi chú
            </span>
          )}

          {task.tags.map((tg) => (
            <button
              key={tg}
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onClickTag(tg);
              }}
              className="px-2 py-0.5 rounded-md bg-teal-50 dark:bg-teal-950/60 text-teal-700 dark:text-teal-300 hover:bg-teal-100 cursor-pointer"
            >
              #{tg}
            </button>
          ))}
        </div>

        {task.notes && (
          <p className="text-xs text-slate-500 dark:text-slate-400 line-clamp-2 whitespace-pre-line">
            {task.notes}
          </p>
        )}

        {totalSubs > 0 && (
          <div className="space-y-1 pt-0.5">
            {task.subtasks.map((st) => (
              <button
                key={st.id}
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleSubtask(st.id);
                }}
                className="flex items-center gap-1.5 text-xs text-left hover:text-violet-600 dark:hover:text-violet-400 cursor-pointer"
              >
                {st.done ? (
                  <CheckSquare className="size-3.5 text-emerald-500 shrink-0" />
                ) : (
                  <Square className="size-3.5 text-slate-400 shrink-0" />
                )}
                <span
                  className={
                    st.done
                      ? "line-through text-slate-400 dark:text-slate-500"
                      : "text-slate-600 dark:text-slate-300"
                  }
                >
                  {st.title}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>

      <button
        type="button"
        aria-label="Xoá task"
        onClick={(e) => {
          e.stopPropagation();
          onDelete();
        }}
        className="opacity-0 group-hover:opacity-100 p-1.5 rounded-md text-slate-400 hover:text-red-500 hover:bg-red-50 dark:hover:bg-red-950/40 transition cursor-pointer shrink-0"
      >
        <Trash2 className="size-4" />
      </button>
    </div>
  );
};
