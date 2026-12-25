import type {
  Task,
  Priority,
  ChatResponse,
  ChatMessage,
  WorkspaceSnapshot,
  AiSettings,
} from "../types/todo";
export type View =
  | "overview"
  | "today"
  | "upcoming"
  | "overdue"
  | "high"
  | "completed"
  | "unscheduled"
  | "week"
  | "trash"
  | "stats"
  | "all";
export type Draft = Pick<
  Task,
  | "title"
  | "priority"
  | "due_at"
  | "project_id"
  | "tags"
  | "notes"
  | "subtasks"
  | "recurrence"
  | "status"
>;
export type Change =
  | { kind: "save"; value: Draft; task?: Task }
  | { kind: "delete" | "restore" | "removeProject"; id: string }
  | { kind: "project"; name: string; color: string };
export interface Store {
  load: () => Promise<WorkspaceSnapshot>;
  week?: (from: string, to: string) => Promise<Task[]>;
  batch?: (changes: Change[]) => Promise<void>;
  change: (c: Change) => Promise<void>;
  chat: (
    msg: string,
    history: ChatMessage[],
    offset: number,
  ) => Promise<ChatResponse>;
  confirm: (id: string, selected: number[]) => Promise<ChatResponse>;
  getAiSettings: () => Promise<AiSettings>;
  setAiSettings: (
    mode: "system" | "custom",
    key: string | null,
  ) => Promise<AiSettings>;
  sync?: () => Promise<WorkspaceSnapshot>;
  listen?: (fn: (s: WorkspaceSnapshot) => void) => Promise<() => void>;
}
export const priorities: Record<Priority, string> = {
  high: "Cao",
  medium: "Trung bình",
  low: "Thấp",
};
export const repeats = {
  none: "Không lặp",
  daily: "Hằng ngày",
  weekly: "Hằng tuần",
  monthly: "Hằng tháng",
};
export const day = (d: Date) =>
  [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, "0"),
    String(d.getDate()).padStart(2, "0"),
  ].join("-");
export function plus(d: Date, n: number) {
  const r = new Date(d);
  r.setDate(d.getDate() + n);
  return r;
}
export function monday(d: Date) {
  const r = plus(d, -((d.getDay() + 6) % 7));
  r.setHours(0, 0, 0, 0);
  return r;
}
export const time = (d: Date) => d.toTimeString().slice(0, 5);
export const local = (iso: string | null) =>
  iso ? day(new Date(iso)) + "T" + time(new Date(iso)) : "";
export function move(iso: string | null, target: string) {
  return target
    ? new Date(
        target + "T" + (iso ? time(new Date(iso)) : "17:00"),
      ).toISOString()
    : null;
}
export function matches(t: Task, v: View, now: Date) {
  if (t.deleted_at)
    return v === "trash" && +now - Date.parse(t.deleted_at) < 30 * 86400000;
  if (v === "trash") return false;
  if (v === "all") return true;
  if (t.status === "complete") return v === "completed";
  const due = t.due_at && new Date(t.due_at);
  switch (v) {
    case "today":
      return !!due && day(due) === day(now);
    case "upcoming":
      return !!due && due >= now;
    case "overdue":
      return !!due && due < now;
    case "high":
      return t.priority === "high";
    case "unscheduled":
      return !due;
    case "completed":
      return false;
    default:
      return true;
  }
}
export function progress(tasks: Task[], now: Date) {
  const live = tasks.filter((t) => !t.deleted_at),
    today = day(now),
    scheduled = live.filter((t) => local(t.due_at).slice(0, 10) === today),
    done = scheduled.filter((t) => t.status === "complete").length;
  const dates = live.flatMap((t) =>
      t.completed_at ? [local(t.completed_at).slice(0, 10)] : [],
    ),
    set = new Set(dates);
  let streak = 0,
    cursor = set.has(today) ? now : plus(now, -1);
  while (set.has(day(cursor))) {
    streak++;
    cursor = plus(cursor, -1);
  }
  const week = day(monday(now)),
    month = today.slice(0, 7);
  return {
    done,
    total: scheduled.length,
    percent: scheduled.length ? Math.round((done * 100) / scheduled.length) : 0,
    streak,
    week: dates.filter((d) => d >= week && d <= today).length,
    month: dates.filter((d) => d.startsWith(month) && d <= today).length,
    dates,
  };
}
