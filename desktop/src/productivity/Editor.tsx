import { useState, useEffect } from "react";
import type { Task, Project } from "../types/todo";
import type { Draft } from "./model";
import { local, day, plus, move, priorities, repeats } from "./model";
import { CalendarPlus, Plus, Trash2, SlidersHorizontal, X } from "lucide-react";
export function DatePicker({
  due,
  change,
}: {
  due: string | null;
  change: (value: string | null) => void;
}) {
  return (
    <div className="date-choices">
      {["Hôm nay", "Ngày mai", "Tuần sau"].map((label, i) => (
        <button
          type="button"
          key={label}
          onClick={() => change(move(due, day(plus(new Date(), [0, 1, 7][i]))))}
        >
          {label}
        </button>
      ))}
      <input
        aria-label="Chọn ngày"
        type="date"
        value={local(due).slice(0, 10)}
        onChange={(e) => change(move(due, e.target.value))}
      />
      {due && (
        <button type="button" onClick={() => change(null)}>
          Bỏ hạn
        </button>
      )}
    </div>
  );
}
export function Editor({
  task,
  projects,
  project,
  defaultDate,
  save,
  remove,
  busy,
}: {
  task?: Task;
  projects: Project[];
  project: string;
  defaultDate?: string;
  save: (v: Draft) => Promise<boolean>;
  remove?: () => void;
  busy: boolean;
}) {
  const fresh = (): Draft => ({
    title: "",
    notes: "",
    priority: "medium",
    recurrence: "none",
    status: "active",
    tags: [],
    subtasks: [],
    project_id: project || null,
    due_at: defaultDate ? move(null, defaultDate) : null,
  });
  const [v, set] = useState<Draft>(task || fresh),
    [tags, tag] = useState(task?.tags.join(", ") || ""),
    [open, expand] = useState(!!task);
  useEffect(() => {
    if (task || !open) return;
    const close = (e: KeyboardEvent) => {
      if (e.key === "Escape") expand(false);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [task, open]);
  function patch(p: Partial<Draft>) {
    set({ ...v, ...p });
  }
  const add = () =>
    patch({
      subtasks: [
        ...v.subtasks,
        { id: crypto.randomUUID(), title: "", done: false },
      ],
    });
  return (
    <form
      className={task ? "editing" : "quick"}
      onSubmit={async (e) => {
        e.preventDefault();
        if (!v.title.trim() || busy) return;
        const ok = await save({
          ...v,
          title: v.title.trim(),
          subtasks: v.subtasks.filter((s) => s.title.trim()),
          tags: tags
            .split(",")
            .map((t) => t.trim().replace(/^#/, ""))
            .filter(Boolean),
        });
        if (ok && !task) {
          set(fresh());
          tag("");
          expand(false);
        }
      }}
    >
      <div className="line">
        {!task && <Plus className="aqua" />}
        <input
          id={task ? "edit-title" : "quick-title"}
          required
          placeholder="Thêm việc cần làm…"
          aria-label="Tên công việc"
          value={v.title}
          onChange={(e) => patch({ title: e.target.value })}
        />
        {!task && (
          <>
            <button
              type="button"
              title="Tùy chọn nâng cao"
              aria-expanded={open}
              onClick={() => expand(!open)}
            >
              <SlidersHorizontal />
            </button>
            <button className="primary" disabled={busy}>
              Thêm
            </button>
          </>
        )}
      </div>
      {open && (
        <div className="fields">
          <label>
            Hạn hoàn thành
            <input
              type="datetime-local"
              value={local(v.due_at)}
              onChange={(e) =>
                patch({
                  due_at: e.target.value
                    ? new Date(e.target.value).toISOString()
                    : null,
                })
              }
            />
          </label>
          <DatePicker due={v.due_at} change={(due_at) => patch({ due_at })} />
          <div className="pair">
            <label>
              Ưu tiên
              <select
                value={v.priority}
                onChange={(e) =>
                  patch({ priority: e.target.value as Draft["priority"] })
                }
              >
                {Object.entries(priorities).map(([k, s]) => (
                  <option value={k} key={k}>
                    {s}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Lặp lại
              <select
                value={v.recurrence}
                onChange={(e) =>
                  patch({ recurrence: e.target.value as Draft["recurrence"] })
                }
              >
                {Object.entries(repeats).map(([k, s]) => (
                  <option value={k} key={k}>
                    {s}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <label>
            Danh mục
            <select
              value={v.project_id || ""}
              onChange={(e) => patch({ project_id: e.target.value || null })}
            >
              <option value="">Không có danh mục</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            Nhãn
            <input
              placeholder="Học tập, cá nhân…"
              value={tags}
              onChange={(e) => tag(e.target.value)}
            />
          </label>
          <label>
            Ghi chú
            <textarea
              rows={3}
              maxLength={2000}
              value={v.notes}
              onChange={(e) => patch({ notes: e.target.value })}
            />
          </label>
          <strong>
            Checklist · {v.subtasks.filter((s) => s.done).length}/
            {v.subtasks.length}
          </strong>
          {v.subtasks.map((s, i) => (
            <div className="line" key={s.id}>
              <input
                type="checkbox"
                aria-label={"Xong bước " + (i + 1)}
                checked={s.done}
                onChange={() =>
                  patch({
                    subtasks: v.subtasks.map((x) =>
                      x === s ? { ...x, done: !x.done } : x,
                    ),
                  })
                }
              />
              <input
                autoFocus={!s.title}
                aria-label={"Bước " + (i + 1)}
                placeholder="Nhập bước mới"
                maxLength={200}
                value={s.title}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    if (v.subtasks.length < 20) add();
                  }
                }}
                onChange={(e) =>
                  patch({
                    subtasks: v.subtasks.map((x) =>
                      x === s ? { ...x, title: e.target.value } : x,
                    ),
                  })
                }
              />
              <button
                type="button"
                title="Xóa bước"
                onClick={() =>
                  patch({ subtasks: v.subtasks.filter((x) => x !== s) })
                }
              >
                <X />
              </button>
            </div>
          ))}
          <button
            type="button"
            disabled={v.subtasks.length >= 20}
            onClick={add}
          >
            <Plus />
            Thêm bước
          </button>
          <div className="line">
            <button className="primary" disabled={busy}>
              {task ? "Lưu thay đổi" : "Thêm công việc"}
            </button>
            {task && (
              <button type="button" className="danger" onClick={remove}>
                <Trash2 />
                Xóa
              </button>
            )}
          </div>
        </div>
      )}
      {!open && defaultDate && v.title && (
        <button type="button" onClick={() => expand(true)}>
          <CalendarPlus />
          {local(v.due_at).replace("T", " ")}
        </button>
      )}
    </form>
  );
}
