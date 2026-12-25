import { useEffect, useMemo, useState, useRef } from "react";
import {
  CalendarDays,
  CalendarClock,
  CalendarCheck,
  Check,
  CheckCheck,
  ChevronDown,
  Circle,
  Cloud,
  CloudOff,
  FolderOpen,
  Inbox,
  LayoutGrid,
  PanelLeft,
  Plus,
  Search,
  Settings,
  Sparkles,
  Trash2,
  X,
  Sun,
  Moon,
  ChartColumn,
  Flag,
  Clock3,
  LogOut,
  RotateCcw,
  ListChecks,
  Repeat2,
  SlidersHorizontal,
  AlertCircle,
  Layers3,
  PanelRight,
  SquareCheck,
  CalendarPlus,
  List,
  ArrowUpDown,
} from "lucide-react";
import type { AuthUser, Task, WorkspaceSnapshot } from "../types/todo";
import type { Store, View, Change } from "./model";
import {
  day,
  local,
  matches,
  monday,
  move,
  plus,
  priorities,
  progress,
} from "./model";
import { DatePicker, Editor } from "./Editor";
import Planner from "./Planner";
import Assistant from "./Assistant";
import { Focus, Insights } from "./Insights";
import Confirmation, { type PendingAction } from "./Confirmation";

const nav = [
  ["overview", "Tổng quan", LayoutGrid],
  ["today", "Hôm nay", CalendarCheck],
  ["week", "Lịch tuần", CalendarDays],
  ["upcoming", "Sắp tới", CalendarClock],
  ["overdue", "Quá hạn", AlertCircle],
  ["high", "Ưu tiên cao", Flag],
  ["unscheduled", "Chưa đặt hạn", Inbox],
  ["completed", "Đã xong", CheckCheck],
  ["all", "Tất cả", Layers3],
  ["stats", "Thống kê", ChartColumn],
  ["trash", "Thùng rác", Trash2],
] as const;
function usePreference(key: string, defaultValue: string) {
  const [value, set] = useState(
    () => localStorage.getItem(key) ?? defaultValue,
  );
  useEffect(() => localStorage.setItem(key, value), [key, value]);
  return [value, set] as const;
}
const empty: WorkspaceSnapshot = {
  tasks: [],
  projects: [],
  sync_status: {
    pending_count: 0,
    is_online: true,
    last_error: null,
    last_sync_at: null,
  },
};
export default function Workspace({
  store,
  user,
  initial,
  account,
  maintenance,
  logout,
}: {
  store: Store;
  user: AuthUser;
  initial?: WorkspaceSnapshot;
  account: () => void;
  maintenance?: React.ReactNode;
  logout: () => void;
}) {
  const [snap, set] = useState(initial || empty),
    [now, tick] = useState(new Date()),
    [view, go] = useState<View>("overview"),
    [project, filterProject] = useState(""),
    [tag, filterTag] = useState(""),
    [q, search] = useState(""),
    [priority, filterPriority] = useState(""),
    [created, filterCreated] = useState(""),
    [sort, order] = useState("due"),
    [filters, showFilters] = useState(false),
    [limit, more] = useState(30);
  const [collapsed, collapse] = useState(false),
    [menu, toggle] = useState(false),
    [panel, open] = useState<"detail" | "chat" | "settings" | "">(
      innerWidth >= 1150 ? "chat" : "",
    ),
    [task, select] = useState<Task>(),
    [toast, say] = useState(""),
    [busy, lock] = useState(false),
    [pending, ask] = useState<PendingAction>(),
    [dateId, dates] = useState(""),
    [stepsId, showSteps] = useState(""),
    [multi, enable] = useState(false),
    [ids, choose] = useState<string[]>([]),
    [offset, week] = useState(0),
    [weekTasks, range] = useState<Task[]>(),
    [online, connect] = useState(navigator.onLine),
    [newProject, create] = useState(false);
  const [dark, theme] = usePreference("todoapp_dark", "0"),
    [density, compact] = usePreference("miku.density", "regular"),
    [wall, background] = usePreference("miku.wall", "mint"),
    [motion, animate] = usePreference("miku.motion", "on");
  const main = useRef<HTMLDivElement>(null);
  const today = day(now),
    start = useMemo(
      () => plus(monday(new Date(today + "T12:00")), offset * 7),
      [today, offset],
    ),
    { tasks, projects, sync_status: sync } = snap,
    stats = useMemo(() => progress(tasks, now), [tasks, today]);
  const counts = useMemo(
    () =>
      Object.fromEntries(
        nav.map(([id]) => [
          id,
          tasks.filter((t) => matches(t, id, now)).length,
        ]),
      ),
    [tasks, now],
  );
  const tags = Array.from(
    new Set(tasks.filter((t) => !t.deleted_at).flatMap((t) => t.tags)),
  );
  const fail = (e: unknown) => say(String(e));
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark === "1");
  }, [dark]);
  useEffect(() => {
    if (toast) {
      const t = setTimeout(() => say(""), 3500);
      return () => clearTimeout(t);
    }
  }, [toast]);
  useEffect(() => {
    let active = true;
    const refresh = (s: WorkspaceSnapshot) => {
      if (active) set(s);
    };
    const unlisten = store.listen?.(refresh);
    if (!initial)
      store
        .load()
        .then(refresh)
        .then(() => store.sync?.().then(refresh))
        .catch(fail);
    const update = () => {
      connect(navigator.onLine);
      tick(new Date());
      if (navigator.onLine)
        (store.sync || store.load)().then(refresh).catch(fail);
    };
    const timer = setInterval(() => tick(new Date()), 30000);
    window.addEventListener("online", update);
    window.addEventListener("offline", update);
    return () => {
      active = false;
      unlisten?.then((f) => f());
      clearInterval(timer);
      window.removeEventListener("online", update);
      window.removeEventListener("offline", update);
    };
  }, [store]);
  useEffect(() => {
    let current = true;
    range(undefined);
    if (view === "week" && store.week)
      store
        .week(start.toISOString(), plus(start, 7).toISOString())
        .then((rows) => {
          if (current) range(rows);
        })
        .catch(fail);
    return () => {
      current = false;
    };
  }, [start, view, snap, store]);
  useEffect(() => {
    more(30);
    showSteps("");
    choose([]);
    dates("");
    main.current?.scrollTo(0, 0);
  }, [view, q, tag, project, priority, created]);
  const reset = () => {
    filterTag("");
    filterProject("");
    filterPriority("");
    filterCreated("");
    search("");
  };
  function navigate(v: View) {
    go(v);
    reset();
    toggle(false);
    enable(false);
    if (innerWidth < 1150 || v === "week") open("");
    if (v === "week") week(0);
  }
  function quick() {
    if (["trash", "stats"].includes(view)) navigate("overview");
    toggle(false);
    if (innerWidth < 1150) open("");
    requestAnimationFrame(() =>
      document.getElementById("quick-title")?.focus(),
    );
  }
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (document.querySelector('dialog[open], [role="dialog"]')) return;
      if (e.key === "Escape") {
        showSteps("");
        dates("");
        open("");
        toggle(false);
        showFilters(false);
        enable(false);
        choose([]);
        (document.activeElement as HTMLElement)?.blur();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        toggle(false);
        if (innerWidth < 1150) open("");
        document.getElementById("mt-search")?.focus();
      } else if (
        !e.altKey &&
        !e.metaKey &&
        !e.ctrlKey &&
        e.key.toLowerCase() === "n" &&
        !(e.target as HTMLElement).closest(
          "input,textarea,select,[contenteditable]",
        )
      ) {
        e.preventDefault();
        quick();
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [view]);
  async function commit(changes: Change[], message = "Đã lưu thay đổi") {
    if (busy || !changes.length) return false;
    lock(true);
    let ok = false;
    try {
      if (changes.length > 1 && store.batch) await store.batch(changes);
      else for (const c of changes) await store.change(c);
      ok = true;
      choose([]);
      dates("");
      say(message);
    } catch (e) {
      fail(e);
    } finally {
      try {
        set(await store.load());
      } catch (e) {
        fail(e);
      }
      lock(false);
    }
    return ok;
  }
  const patch = (t: Task, p: Partial<Task>): Change => ({
    kind: "save",
    value: { ...t, ...p },
    task: t,
  });
  const reschedule = (t: Task, d: string) =>
    commit([patch(t, { due_at: move(t.due_at, d) })], "Đã đổi hạn");
  const edit = (t: Task) => {
    select(t);
    open("detail");
    dates("");
  };
  function remove(rows: Task[]) {
    ask({ kind: "trash", tasks: rows });
  }
  async function apply(action: PendingAction) {
    if (busy) return;
    ask(undefined);
    if (action.kind === "logout") return logout();
    if (action.kind === "removeProject") {
      if (
        !projects.some(
          (p) =>
            p.id === action.project.id &&
            p.updated_at === action.project.updated_at,
        )
      )
        return say("Danh mục đã thay đổi. Hãy kiểm tra lại.");
      if (
        await commit(
          [{ kind: "removeProject", id: action.project.id }],
          "Đã xóa danh mục",
        )
      )
        filterProject("");
      return;
    }
    const versions = new Map(
      tasks.filter((t) => !t.deleted_at).map((t) => [t.id, t.updated_at]),
    );
    if (action.tasks.some((t) => versions.get(t.id) !== t.updated_at))
      return say("Công việc đã thay đổi. Hãy kiểm tra lại trước khi xác nhận.");
    if (action.kind === "trash") {
      const ok = await commit(
        action.tasks.map((t) => ({ kind: "delete", id: t.id })),
        "Đã chuyển vào thùng rác",
      );
      if (ok && action.tasks.some((r) => r.id === task?.id)) {
        select(undefined);
        open("");
      }
    } else if (action.kind === "complete") {
      await commit(
        action.tasks.map((t) => patch(t, { status: "complete" })),
        "Đã hoàn thành công việc đã chọn",
      );
    } else if (action.kind === "schedule") {
      await commit(
        action.tasks.map((t) =>
          patch(t, { due_at: move(t.due_at, action.date) }),
        ),
        "Đã đổi hạn",
      );
    }
  }
  const filtered = (view === "week" && weekTasks ? weekTasks : tasks)
    .filter(
      (t) =>
        matches(t, view, now) &&
        (!project || t.project_id === project) &&
        (!tag || t.tags.includes(tag)) &&
        (!priority || priority === t.priority) &&
        (!created || local(t.created_at).startsWith(created)) &&
        [t.title, t.notes, ...t.tags]
          .join(" ")
          .toLocaleLowerCase()
          .includes(q.trim().toLocaleLowerCase()),
    )
    .sort((a, b) => {
      const byDate = (a.due_at || "z").localeCompare(b.due_at || "z"),
        prio = ["high", "medium", "low"];
      return (
        (sort === "priority"
          ? prio.indexOf(a.priority) - prio.indexOf(b.priority)
          : sort === "due"
            ? byDate
            : 0) || b.created_at.localeCompare(a.created_at)
      );
    });
  const rows = filtered.filter((t) => ids.includes(t.id));
  const selected = tasks.find((t) => t.id === task?.id && !t.deleted_at);
  useEffect(() => {
    if (panel !== "detail" && selected?.updated_at !== task?.updated_at)
      select(selected);
  }, [selected, panel, task]);
  const heading = nav.find(([id]) => id === view)?.[1];
  const visible = (
    view === "overview"
      ? [...filtered].sort(
          (a, b) =>
            Number(b.priority === "high" && matches(b, "today", now)) -
            Number(a.priority === "high" && matches(a, "today", now)),
        )
      : filtered
  ).slice(0, limit);
  const important = visible.filter(
    (t) => t.priority === "high" && matches(t, "today", now),
  );
  const isList = !["week", "stats", "trash"].includes(view);
  function card(t: Task) {
    const late = matches(t, "overdue", now),
      done = t.status === "complete",
      p = projects.find((x) => x.id === t.project_id);
    return (
      <article
        key={t.id}
        className={
          "task " +
          (done ? "done " : "") +
          (selected?.id === t.id && panel === "detail" ? "active" : "")
        }
      >
        {view === "trash" ? (
          <>
            <div className="grow">
              <b>{t.title}</b>
              <small>Đã xóa · {local(t.deleted_at).replace("T", " ")}</small>
            </div>
            <button
              onClick={() =>
                commit([{ kind: "restore", id: t.id }], "Đã khôi phục")
              }
            >
              <RotateCcw />
              Khôi phục
            </button>
          </>
        ) : (
          <>
            {multi ? (
              <input
                type="checkbox"
                aria-label={"Chọn " + t.title}
                checked={ids.includes(t.id)}
                onChange={(e) =>
                  choose(
                    e.target.checked
                      ? [...ids, t.id]
                      : ids.filter((x) => x !== t.id),
                  )
                }
              />
            ) : (
              <button
                title={done ? "Mở lại" : "Hoàn thành"}
                disabled={busy}
                className="check"
                onClick={() =>
                  commit(
                    [patch(t, { status: done ? "active" : "complete" })],
                    done ? "Đã mở lại" : "Hoàn thành! Bạn làm tốt lắm ✨",
                  )
                }
              >
                {done ? <CheckCheck /> : <Circle />}
              </button>
            )}
            <div className="grow">
              <button className="task-name" onClick={() => edit(t)}>
                {t.title}
              </button>
              <div className="meta">
                {p && (
                  <span>
                    <i style={{ backgroundColor: p.color }} />
                    {p.name}
                  </span>
                )}
                {!!t.subtasks.length && (
                  <button
                    title="Xem checklist"
                    aria-expanded={stepsId === t.id}
                    onClick={() => showSteps(stepsId === t.id ? "" : t.id)}
                  >
                    <ListChecks />
                    {t.subtasks.filter((s) => s.done).length}/
                    {t.subtasks.length}
                  </button>
                )}
                {t.recurrence !== "none" && <Repeat2 />}
                {t.tags.map((x) => (
                  <button key={x} onClick={() => filterTag(x)}>
                    #{x}
                  </button>
                ))}
              </div>
            </div>
            <span className={"badge " + t.priority}>
              {priorities[t.priority]}
            </span>
            <button
              className={late ? "danger due" : "due"}
              title="Đổi hạn nhanh"
              onClick={() => dates(dateId === t.id ? "" : t.id)}
            >
              {t.due_at ? (
                <>
                  <Clock3 />
                  {late ? "Quá hạn · " : ""}
                  {local(t.due_at).startsWith(today)
                    ? ""
                    : new Date(t.due_at).toLocaleDateString("vi-VN", {
                        day: "2-digit",
                        month: "2-digit",
                      }) + " "}
                  {local(t.due_at).slice(-5)}
                </>
              ) : (
                <CalendarPlus />
              )}
            </button>
            {stepsId === t.id && (
              <div className="steps">
                {t.subtasks.map((s) => (
                  <label key={s.id} className="line">
                    <input
                      type="checkbox"
                      checked={s.done}
                      disabled={busy}
                      onChange={() =>
                        commit([
                          patch(t, {
                            subtasks: t.subtasks.map((x) =>
                              x === s ? { ...x, done: !x.done } : x,
                            ),
                          }),
                        ])
                      }
                    />
                    {s.title}
                  </label>
                ))}
                <button onClick={() => edit(t)}>
                  <ListChecks />
                  Chỉnh sửa các bước
                </button>
              </div>
            )}
            {dateId === t.id && (
              <DatePicker
                due={t.due_at}
                change={(due_at) => commit([patch(t, { due_at })])}
              />
            )}
          </>
        )}
      </article>
    );
  }
  const navButton = ([id, label, Icon]: (typeof nav)[number]) => (
    <button
      key={id}
      title={label}
      className={view === id ? "chosen" : ""}
      onClick={() => navigate(id)}
    >
      <Icon />
      <span>{label}</span>
      {!["overview", "week", "stats"].includes(id) && counts[id] > 0 && (
        <small>{counts[id]}</small>
      )}
    </button>
  );
  return (
    <div
      className={[
        "mt",
        density,
        wall,
        motion === "off" ? "still" : "",
        collapsed ? "collapsed" : "",
        menu ? "menu" : "",
        panel ? "with-panel" : "",
      ].join(" ")}
    >
      {(menu || panel) && (
        <button
          className={"veil " + (menu ? "for-menu" : "")}
          aria-label="Đóng"
          onClick={() => {
            toggle(false);
            open("");
          }}
        />
      )}
      <aside className="side">
        <div className="brand">
          <img src="/img/miku-icon.png" alt="" />
          <strong>
            Miku<span>Todo</span>
          </strong>
          <button
            title="Thu gọn"
            onClick={() =>
              innerWidth < 800 ? toggle(false) : collapse(!collapsed)
            }
          >
            <PanelLeft />
          </button>
        </div>
        <div className="nav-scroll">
          <nav>{nav.slice(0, 9).map(navButton)}</nav>
          <div className="categories">
            <h4>
              Danh mục
              <button title="Thêm danh mục" onClick={() => create(!newProject)}>
                <Plus />
              </button>
            </h4>
            {newProject && (
              <form
                className="line"
                onSubmit={async (e) => {
                  e.preventDefault();
                  const f = new FormData(e.currentTarget);
                  if (
                    await commit(
                      [
                        {
                          kind: "project",
                          name: String(f.get("name")),
                          color: String(f.get("color")),
                        },
                      ],
                      "Đã tạo danh mục",
                    )
                  )
                    create(false);
                }}
              >
                <input autoFocus name="name" required placeholder="Tên mới" />
                <input type="color" name="color" defaultValue="#16b8ac" />
                <button title="Lưu">
                  <Check />
                </button>
              </form>
            )}
            {!projects.length && (
              <button onClick={() => create(true)}>
                <FolderOpen />
                Tạo danh mục
              </button>
            )}
            {projects.map((p) => (
              <div key={p.id} className="line">
                <button
                  className={"grow " + (project === p.id ? "chosen" : "")}
                  onClick={() => {
                    if (view === "stats") go("overview");
                    filterProject(project === p.id ? "" : p.id);
                    toggle(false);
                  }}
                >
                  <i style={{ backgroundColor: p.color }} />
                  {p.name}
                </button>
                <button
                  title="Xóa danh mục"
                  onClick={() => ask({ kind: "removeProject", project: p })}
                >
                  <X />
                </button>
              </div>
            ))}
            {!!tags.length && (
              <>
                <h4>Nhãn</h4>
                <div className="chips">
                  {tags.map((x) => (
                    <button
                      className={tag === x ? "chosen" : ""}
                      key={x}
                      onClick={() => {
                        if (view === "stats") go("overview");
                        filterTag(tag === x ? "" : x);
                        toggle(false);
                      }}
                    >
                      #{x}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
          <nav>{nav.slice(9).map(navButton)}</nav>
        </div>
        <div className="foot">
          <button
            title="Cài đặt"
            onClick={() => {
              open("settings");
              toggle(false);
            }}
          >
            <Settings />
            <span>Cài đặt</span>
          </button>
          <button
            title={sync.last_error || "Đồng bộ ngay"}
            onClick={() => (store.sync || store.load)().then(set).catch(fail)}
          >
            {online && sync.is_online ? <Cloud /> : <CloudOff />}
            <span>
              {!online || !sync.is_online
                ? "Ngoại tuyến"
                : sync.pending_count
                  ? "Chờ đồng bộ · " + sync.pending_count
                  : "Đã đồng bộ"}
            </span>
          </button>
        </div>
      </aside>
      <div className="center">
        <header className="toolbar">
          <button
            className="mobile-only"
            title="Điều hướng"
            onClick={() => toggle(true)}
          >
            <PanelLeft />
          </button>
          <div className="search">
            <Search />
            <input
              id="mt-search"
              type="search"
              placeholder="Tìm công việc…"
              aria-label="Tìm công việc"
              value={q}
              onChange={(e) => {
                if (view === "stats") go("all");
                search(e.target.value);
              }}
            />
            <kbd>Ctrl K</kbd>
          </div>
          <Focus id={user.id} />
          <button
            title="Sáng / tối"
            onClick={() => theme(dark === "1" ? "0" : "1")}
          >
            {dark === "1" ? <Sun /> : <Moon />}
          </button>
          <button
            className="aqua"
            title="Miku Assistant"
            onClick={() => open(panel === "chat" ? "" : "chat")}
          >
            {panel ? <PanelRight /> : <Sparkles />}
          </button>
        </header>
        <div className="scroll" ref={main}>
          <div className="content">
            {view === "overview" ? (
              <>
                <section className="hero">
                  <div>
                    <small>
                      {now.toLocaleDateString("vi-VN", {
                        weekday: "long",
                        day: "numeric",
                        month: "long",
                      })}
                    </small>
                    <h1>
                      Chào buổi{" "}
                      {now.getHours() < 12
                        ? "sáng"
                        : now.getHours() < 18
                          ? "chiều"
                          : "tối"}
                      , {user.username}!
                    </h1>
                    <p>
                      {stats.total
                        ? "Bạn đã hoàn thành " +
                          stats.done +
                          "/" +
                          stats.total +
                          " việc hôm nay."
                        : "Hôm nay bạn chưa có việc đến hạn."}
                    </p>
                    <div className="line">
                      <progress max={100} value={stats.percent} />
                      <b>{stats.percent}%</b>
                    </div>
                  </div>
                  <img src="/img/miku-portrait.webp" alt="Miku" />
                  <span aria-hidden="true">✦</span>
                </section>
                <div className="metrics">
                  {[nav[1], nav[4], nav[5]].map(([id, label, Icon]) => (
                    <button key={id} onClick={() => navigate(id)}>
                      <Icon />
                      <span>{label}</span>
                      <b>{counts[id]}</b>
                    </button>
                  ))}
                </div>
              </>
            ) : (
              <h1>{heading}</h1>
            )}
            {view === "stats" ? (
              <Insights stats={stats} now={now} />
            ) : (
              <>
                {view !== "trash" ? (
                  <Editor
                    key={project + view + (view === "today" ? today : "")}
                    busy={busy}
                    projects={projects}
                    project={project}
                    defaultDate={view === "today" ? today : undefined}
                    save={(v) =>
                      commit([{ kind: "save", value: v }], "Đã thêm công việc")
                    }
                  />
                ) : (
                  <p>Có thể khôi phục công việc trong 30 ngày sau khi xóa.</p>
                )}
                <div className="list-head">
                  <h2>
                    {view === "overview"
                      ? "Việc cần làm"
                      : view === "week"
                        ? "Lên lịch"
                        : view === "trash"
                          ? "Đã xóa"
                          : "Danh sách"}
                    <small>{view === "week" ? "" : filtered.length}</small>
                  </h2>
                  {isList && (
                    <button
                      title="Chọn nhiều"
                      className={multi ? "chosen" : ""}
                      onClick={() => {
                        enable(!multi);
                        choose([]);
                      }}
                    >
                      <SquareCheck />
                    </button>
                  )}
                  <button
                    title="Bộ lọc và sắp xếp"
                    onClick={() => showFilters(!filters)}
                  >
                    <SlidersHorizontal />
                  </button>
                  <button
                    title={view === "week" ? "Danh sách" : "Lịch tuần"}
                    onClick={() => {
                      go(view === "week" ? "overview" : "week");
                      open("");
                      enable(false);
                    }}
                  >
                    {view === "week" ? <List /> : <CalendarDays />}
                  </button>
                </div>
                {filters && (
                  <div className="filters">
                    <select
                      aria-label="Ưu tiên"
                      value={priority}
                      onChange={(e) => filterPriority(e.target.value)}
                    >
                      <option value="">Mọi ưu tiên</option>
                      {Object.entries(priorities).map(([k, s]) => (
                        <option key={k} value={k}>
                          {s}
                        </option>
                      ))}
                    </select>
                    <label>
                      Ngày tạo{" "}
                      <input
                        type="date"
                        value={created}
                        onChange={(e) => filterCreated(e.target.value)}
                      />
                    </label>
                    <label>
                      <ArrowUpDown />
                      <select
                        aria-label="Sắp xếp"
                        value={sort}
                        onChange={(e) => order(e.target.value)}
                      >
                        <option value="due">Hạn chót</option>
                        <option value="new">Mới nhất</option>
                        <option value="priority">Ưu tiên</option>
                      </select>
                    </label>
                  </div>
                )}
                {(project || tag || priority || created || q) && (
                  <div className="chips">
                    <button onClick={reset}>
                      {[
                        projects.find((p) => p.id === project)?.name,
                        tag && "#" + tag,
                        priority && priorities[priority as Task["priority"]],
                        created,
                        q,
                      ]
                        .filter(Boolean)
                        .join(" · ")}{" "}
                      <X />
                    </button>
                  </div>
                )}
                {multi && isList && (
                  <div className="batch">
                    <button
                      onClick={() =>
                        choose(
                          rows.length === filtered.length
                            ? []
                            : filtered.map((t) => t.id),
                        )
                      }
                    >
                      Chọn tất cả ({rows.length})
                    </button>
                    <button
                      disabled={!rows.length}
                      onClick={() => ask({ kind: "complete", tasks: rows })}
                    >
                      <Check />
                      Xong
                    </button>
                    <button
                      disabled={!rows.length}
                      onClick={() => dates(dateId ? "" : "batch")}
                    >
                      <CalendarPlus />
                      Đổi hạn
                    </button>
                    <button
                      className="danger"
                      disabled={!rows.length}
                      onClick={() => remove(rows)}
                    >
                      <Trash2 />
                      Xóa
                    </button>
                    {dateId === "batch" && (
                      <DatePicker
                        due={null}
                        change={(date) => {
                          if (date)
                            ask({
                              kind: "schedule",
                              date: local(date).slice(0, 10),
                              tasks: rows,
                            });
                        }}
                      />
                    )}
                  </div>
                )}
                {view === "week" ? (
                  <Planner
                    tasks={filtered}
                    start={start}
                    shift={(n) => week(n ? offset + n : 0)}
                    change={reschedule}
                    edit={edit}
                  />
                ) : !filtered.length ? (
                  <div className="nothing">
                    <img src="/img/miku-portrait.webp" alt="" />
                    <strong>
                      {q || project || tag || created || priority
                        ? "Không tìm thấy công việc phù hợp"
                        : view === "overview"
                          ? "Mình bắt đầu từ việc gì nhỉ?"
                          : "Chưa có công việc ở đây"}
                    </strong>
                    {isList && (
                      <button onClick={quick}>
                        <Plus />
                        Thêm công việc
                      </button>
                    )}
                  </div>
                ) : (
                  <div className="list">
                    {view === "overview" && important.length > 0 ? (
                      <>
                        <h4>Ưu tiên hôm nay</h4>
                        {important.map(card)}
                        {visible.length > important.length && (
                          <h4>Việc khác</h4>
                        )}
                        {visible
                          .filter((t) => !important.includes(t))
                          .map(card)}
                      </>
                    ) : (
                      visible.map(card)
                    )}
                    {limit < filtered.length && (
                      <button onClick={() => more(limit + 30)}>
                        <ChevronDown />
                        Xem thêm
                      </button>
                    )}
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      </div>
      <aside className="right" hidden={!panel}>
        <div className="tabs">
          <button
            className={panel === "chat" ? "chosen" : ""}
            onClick={() => open("chat")}
          >
            <Sparkles />
            Miku
          </button>
          <button
            className={panel === "detail" ? "chosen" : ""}
            onClick={() => open("detail")}
          >
            <ListChecks />
            Chi tiết
          </button>
          <button title="Đóng bảng" onClick={() => open("")}>
            <X />
          </button>
        </div>
        <div hidden={panel !== "chat"} className="assistant-wrap">
          <Assistant
            store={store}
            userId={user.id}
            online={online && sync.is_online}
            projects={projects}
            high={counts.high}
            late={counts.overdue}
            refresh={set}
          />
        </div>
        {panel === "detail" &&
          (selected ? (
            <Editor
              key={selected.id + task?.updated_at}
              task={selected}
              busy={busy}
              projects={projects}
              project={project}
              remove={() => remove([selected])}
              save={async (v) => {
                if (selected.updated_at !== task?.updated_at) {
                  say(
                    "Việc này đã thay đổi. Mở lại để xem bản mới trước khi sửa.",
                  );
                  return false;
                }
                const ok = await commit([patch(task, v)]);
                if (ok) open("");
                return ok;
              }}
            />
          ) : (
            <p>Chọn một công việc để xem chi tiết.</p>
          ))}
        {panel === "settings" && (
          <div className="fields">
            <h2>Cài đặt</h2>
            <label>
              Hình nền
              <select value={wall} onChange={(e) => background(e.target.value)}>
                <option value="mint">Bạc hà</option>
                <option value="lavender">Lavender</option>
                <option value="illustrated">Miku</option>
              </select>
            </label>
            <label>
              Mật độ
              <select value={density} onChange={(e) => compact(e.target.value)}>
                <option value="regular">Thoáng</option>
                <option value="compact">Gọn</option>
              </select>
            </label>
            <label>
              Hiệu ứng
              <select value={motion} onChange={(e) => animate(e.target.value)}>
                <option value="on">Bật</option>
                <option value="off">Tắt</option>
              </select>
            </label>
            <button onClick={account}>
              <Settings />
              Tài khoản và bảo mật
            </button>
            {maintenance}
            <button
              className="danger"
              onClick={() => {
                if (sync.pending_count) ask({ kind: "logout" });
                else logout();
              }}
            >
              <LogOut />
              Đăng xuất
            </button>
          </div>
        )}
      </aside>
      <nav className="bottom">
        {nav.slice(0, 2).map(navButton)}
        <button title="Thêm nhanh" className="primary" onClick={quick}>
          <Plus />
        </button>
        {navButton(nav[2])}
        <button onClick={() => open("chat")}>
          <Sparkles />
          Miku
        </button>
      </nav>
      {pending && (
        <Confirmation
          action={pending}
          busy={busy}
          cancel={() => ask(undefined)}
          accept={() => void apply(pending).catch(fail)}
        />
      )}
      {toast && (
        <div className="mt-toast" role="status">
          {toast}
        </div>
      )}
    </div>
  );
}
