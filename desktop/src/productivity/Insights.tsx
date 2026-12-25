import { useEffect, useState } from "react";
import { Play, Pause, RotateCcw, Timer, Trophy } from "lucide-react";
import { day, monday, plus, progress } from "./model";
type Stats = ReturnType<typeof progress>;
export function Insights({ stats, now }: { stats: Stats; now: Date }) {
  const days = Array.from({ length: 7 }, (_, i) => day(plus(monday(now), i))),
    counts = days.map((d) => stats.dates.filter((x) => x === d).length);
  return (
    <div className="insights">
      <div className="metrics">
        {[
          [stats.week, "Xong tuần này"],
          [stats.month, "Xong tháng này"],
          [stats.streak, "Ngày liên tiếp"],
        ].map(([n, s]) => (
          <div key={s}>
            <b>{n}</b>
            {s}
          </div>
        ))}
      </div>
      <h3>Hoàn thành trong tuần</h3>
      <div className="chart">
        {counts.map((n, i) => (
          <div key={i}>
            {n}
            <i style={{ height: 4 + (n / Math.max(...counts, 1)) * 96 }} />
            {i === 6 ? "CN" : "T" + (i + 2)}
          </div>
        ))}
      </div>
      <h3>
        <Trophy /> Thành tích
      </h3>
      {[
        [stats.dates.length >= 1, "Bước đầu tiên", "Hoàn thành một việc"],
        [stats.streak >= 3, "Giữ nhịp", "Duy trì chuỗi 3 ngày"],
        [stats.week >= 10, "Tuần năng suất", "Hoàn thành 10 việc trong tuần"],
      ].map(([ok, name, goal]) => (
        <p key={String(name)} className={ok ? "aqua" : ""}>
          {ok ? "★" : "☆"} {name} · {goal}
        </p>
      ))}
      <p>
        Miku ·{" "}
        {stats.week
          ? "Bạn đã hoàn thành " +
            stats.week +
            " việc tuần này. Nhớ dành thời gian nghỉ ngơi nhé!"
          : "Mỗi bước nhỏ đều đáng ghi nhận. Cùng bắt đầu nào!"}
      </p>
    </div>
  );
}
const reset = { rest: false, remaining: 1500, end: 0 };
export function Focus({ id }: { id: string }) {
  const key = "miku.focus." + id;
  const [timer, set] = useState<typeof reset>(
      () => JSON.parse(localStorage.getItem(key) || "null") || reset,
    ),
    [now, tick] = useState(Date.now),
    [open, show] = useState(false);
  const seconds = timer.end
    ? Math.max(0, Math.ceil((timer.end - now) / 1000))
    : timer.remaining;
  useEffect(() => {
    localStorage.setItem(key, JSON.stringify(timer));
    if (timer.end) {
      const t = setInterval(() => tick(Date.now()), 500);
      return () => clearInterval(t);
    }
  }, [timer, key]);
  useEffect(() => {
    if (seconds === 0) {
      set({ rest: !timer.rest, remaining: timer.rest ? 1500 : 300, end: 0 });
      show(true);
    }
  }, [seconds, timer.rest]);
  useEffect(() => {
    const close = (e: KeyboardEvent) => {
      if (e.key === "Escape") show(false);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, []);
  const clock =
    String(Math.floor(seconds / 60)).padStart(2, "0") +
    ":" +
    String(seconds % 60).padStart(2, "0");
  return (
    <div className="focus-clock">
      <button title="Pomodoro" onClick={() => show(!open)}>
        <Timer />
        {clock}
      </button>
      {open && (
        <div className="pop">
          <strong>
            {timer.rest ? "Nghỉ ngơi · 5 phút" : "Tập trung · 25 phút"}
          </strong>
          <div className="line">
            <button
              className="primary"
              onClick={() => {
                const n = Date.now();
                tick(n);
                set({
                  ...timer,
                  end: timer.end ? 0 : n + seconds * 1000,
                  remaining: seconds,
                });
              }}
            >
              {timer.end ? <Pause /> : <Play />}
              {timer.end ? "Tạm dừng" : "Bắt đầu"}
            </button>
            <button title="Đặt lại" onClick={() => set(reset)}>
              <RotateCcw />
            </button>
          </div>
          <button onClick={() => show(false)}>Đóng</button>
        </div>
      )}
    </div>
  );
}
