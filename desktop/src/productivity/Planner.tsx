import { ChevronLeft, ChevronRight, CalendarPlus } from "lucide-react";
import { day, local, plus, priorities } from "./model";
import type { Task } from "../types/todo";
export default function Planner({
  tasks,
  start,
  shift,
  change,
  edit,
}: {
  tasks: Task[];
  start: Date;
  shift: (n: number) => void;
  change: (t: Task, d: string) => void;
  edit: (t: Task) => void;
}) {
  const fmt = (d: Date) =>
    d.toLocaleDateString("vi-VN", { day: "2-digit", month: "2-digit" });
  return (
    <>
      <div className="line week-head">
        <button title="Tuần trước" onClick={() => shift(-1)}>
          <ChevronLeft />
        </button>
        <b>
          {fmt(start)} – {fmt(plus(start, 6))} · {plus(start, 6).getFullYear()}
        </b>
        <button title="Tuần sau" onClick={() => shift(1)}>
          <ChevronRight />
        </button>
        <button onClick={() => shift(0)}>Tuần này</button>
      </div>
      <div className="week-grid">
        {Array.from({ length: 8 }, (_, i) => {
          const d = plus(start, i),
            key = i === 7 ? "" : day(d),
            items = tasks.filter((t) => local(t.due_at).slice(0, 10) === key);
          return (
            <section
              key={i}
              data-day={key}
              className={key === day(new Date()) ? "current" : ""}
              onDragOver={(e) => {
                e.preventDefault();
                e.currentTarget.classList.add("drop");
              }}
              onDragLeave={(e) => e.currentTarget.classList.remove("drop")}
              onDrop={(e) => {
                e.preventDefault();
                e.currentTarget.classList.remove("drop");
                const task = tasks.find(
                  (t) => t.id === e.dataTransfer.getData("text/plain"),
                );
                if (task) change(task, key);
              }}
            >
              <h4>
                {i === 7
                  ? "Chưa đặt hạn"
                  : (i === 6 ? "CN" : "T" + (i + 2)) + " · " + fmt(d)}
                <span>{items.length}</span>
              </h4>
              {items.map((t) => (
                <article
                  key={t.id}
                  draggable
                  onDragStart={(e) =>
                    e.dataTransfer.setData("text/plain", t.id)
                  }
                >
                  <button onClick={() => edit(t)}>{t.title}</button>
                  <div className="line">
                    <small className={t.priority}>
                      {priorities[t.priority]}
                    </small>
                    {t.due_at && local(t.due_at).slice(-5)}
                    <label title="Đổi ngày" className="mini-date">
                      <CalendarPlus />
                      <input
                        aria-label={"Đổi ngày " + t.title}
                        type="date"
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            e.currentTarget.showPicker?.();
                          }
                        }}
                        value={key}
                        onChange={(e) => change(t, e.target.value)}
                      />
                    </label>
                  </div>
                </article>
              ))}
            </section>
          );
        })}
      </div>
    </>
  );
}
