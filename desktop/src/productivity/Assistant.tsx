import { useState, useRef, useEffect } from "react";
import { Send, Trash2, Sparkles, KeyRound } from "lucide-react";
import type { Store } from "./model";
import { local, priorities, repeats } from "./model";
import type {
  Proposal,
  WorkspaceSnapshot,
  ChatMessage,
  AiSettings,
  Project,
} from "../types/todo";
const labels: Record<string, string> = {
  title: "Tiêu đề",
  status: "Trạng thái",
  priority: "Ưu tiên",
  due_at: "Hạn",
  project_name: "Danh mục",
  tags: "Nhãn",
  notes: "Ghi chú",
  subtasks: "Checklist",
  recurrence: "Lặp lại",
};
const translations: Record<string, string> = {
  ...priorities,
  ...repeats,
  complete: "Đã xong",
  active: "Đang làm",
};
function describe(k: string, v: unknown) {
  if (!v) return "Không có";
  if (Array.isArray(v)) return v.join(", ") || "Không có";
  const s = String(v);
  if (k === "due_at") return local(s).replace("T", " ");
  return ["status", "priority", "recurrence"].includes(k)
    ? translations[s] || s
    : s;
}
export function Preview({
  proposal: p,
  projects,
  submit,
  busy,
}: {
  proposal: Proposal;
  projects: Project[];
  submit: (ids: number[]) => void;
  busy: boolean;
}) {
  const [selected, choose] = useState(
    p.items.flatMap((x, i) => (x.action === "delete_task" ? [] : [i])),
  );
  return (
    <div className="suggestions">
      <strong>Kiểm tra {p.items.length} thay đổi</strong>
      <small>
        Hết hạn lúc {new Date(p.expires * 1000).toLocaleTimeString("vi-VN")}
      </small>
      {p.items.map(({ action, args, before }, i) => {
        const old: Record<string, unknown> = before
          ? {
              ...before,
              project_name: projects.find((x) => x.id === before.project_id)
                ?.name,
              tags: JSON.parse(before.tags_json),
              subtasks: JSON.parse(before.subtasks_json).map(
                (x: { title: string; done: boolean }) =>
                  (x.done ? "✓ " : "") + x.title,
              ),
            }
          : {};
        return (
          <label key={i}>
            <input
              type="checkbox"
              checked={selected.includes(i)}
              onChange={(e) =>
                choose(
                  e.target.checked
                    ? [...selected, i]
                    : selected.filter((n) => n !== i),
                )
              }
            />
            <span>
              <b>
                {
                  {
                    create_task: "Thêm",
                    update_task: "Sửa",
                    delete_task: "Xóa",
                  }[action]
                }{" "}
                · {before?.title || args.title}
              </b>
              {Object.keys(args)
                .filter((k) => k in labels && !(k === "title" && !before))
                .map((k) => (
                  <small key={k}>
                    {labels[k]} · {before && describe(k, old[k]) + " → "}
                    {describe(k, args[k])}
                  </small>
                ))}
              {args.project_name &&
                !projects.some((x) => x.name === args.project_name) && (
                  <small>Tạo danh mục nếu chưa có</small>
                )}
              {args.status === "complete" &&
                (args.recurrence || before?.recurrence) !== "none" && (
                  <small>Tạo kỳ lặp tiếp theo</small>
                )}
            </span>
          </label>
        );
      })}
      <div className="line">
        <button disabled={busy} onClick={() => submit([])}>
          Hủy
        </button>
        <button
          className="primary"
          disabled={busy || !selected.length}
          onClick={() => submit(selected)}
        >
          Áp dụng ({selected.length})
        </button>
      </div>
    </div>
  );
}
function Keys({ store }: { store: Store }) {
  const [settings, set] = useState<AiSettings>(),
    [key, input] = useState(""),
    [err, error] = useState("");
  useEffect(() => {
    store
      .getAiSettings()
      .then(set)
      .catch((e) => error(String(e)));
  }, [store]);
  async function update(mode: "system" | "custom", value: string | null) {
    try {
      set(await store.setAiSettings(mode, value));
      input("");
      error("");
    } catch (e) {
      error(String(e));
    }
  }
  return (
    <details>
      <summary>
        <KeyRound /> Gemini ·{" "}
        {settings?.mode === "custom" ? "Khóa cá nhân" : "Hệ thống"}
      </summary>
      <div className="fields">
        <input
          type="password"
          autoComplete="off"
          value={key}
          placeholder={
            settings?.has_custom_key
              ? "Đã lưu khóa trên thiết bị"
              : "Nhập khóa cá nhân"
          }
          onChange={(e) => input(e.target.value)}
        />
        <div className="line">
          <button onClick={() => update("system", null)}>Hệ thống</button>
          <button
            disabled={!key.trim() && !settings?.has_custom_key}
            onClick={() => update("custom", key.trim() || null)}
          >
            Cá nhân
          </button>
          <button onClick={() => update("system", "")}>Xóa</button>
        </div>
        {err}
      </div>
    </details>
  );
}
export default function Assistant({
  store,
  userId,
  online,
  refresh,
  projects,
  high,
  late,
}: {
  store: Store;
  userId: string;
  online: boolean;
  refresh: (s: WorkspaceSnapshot) => void;
  projects: Project[];
  high: number;
  late: number;
}) {
  const key = "todoapp_desktop_chat_" + userId;
  const [history, set] = useState<ChatMessage[]>(() => {
      try {
        return JSON.parse(sessionStorage.getItem(key) || "[]");
      } catch {
        return [];
      }
    }),
    [draft, type] = useState(""),
    [busy, wait] = useState(false),
    [proposal, review] = useState<Proposal | null>(),
    [err, error] = useState("");
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    sessionStorage.setItem(key, JSON.stringify(history.slice(-24)));
    end.current?.scrollIntoView({ block: "nearest" });
  }, [history, busy]);
  async function send(selected?: number[]) {
    if (!online || busy || (!selected && (proposal || !draft.trim()))) return;
    wait(true);
    error("");
    try {
      const r =
        selected && proposal
          ? await store.confirm(proposal.id, selected)
          : await store.chat(
              draft.trim(),
              history.slice(-4),
              new Date().getTimezoneOffset(),
            );
      const next = [...history];
      if (!selected) {
        next.push({ role: "user", text: draft });
        type("");
      }
      next.push({ role: "model", text: r.reply_text });
      set(next.slice(-24));
      review(r.proposal);
      refresh(r.snapshot);
    } catch (e) {
      error(String(e));
      if (String(e).includes("hết hạn")) review(null);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="assistant">
      <div className="friend">
        <img src="/img/miku.gif" alt="" />
        <div>
          <b>Miku Assistant</b>
          <small>
            {online ? "Sẵn sàng hỗ trợ" : "Ngoại tuyến · Bản nháp được giữ lại"}
          </small>
        </div>
        <button
          title="Xóa hội thoại"
          disabled={busy || !!proposal}
          onClick={() => set([])}
        >
          <Trash2 />
        </button>
      </div>
      <div className="talk" aria-live="polite">
        {!history.length && (
          <>
            <div className="intro">
              <img src="/img/miku-portrait.webp" alt="Miku" />
              <strong>Mình giúp gì được cho bạn?</strong>
              <p>
                {late
                  ? "Bạn còn " +
                    late +
                    " việc quá hạn. Mình cùng xếp lại lịch nhé?"
                  : high
                    ? "Bắt đầu với " + high + " việc ưu tiên cao nhé!"
                    : "Cùng lên kế hoạch cho một ngày thật vui nhé!"}
              </p>
            </div>
            <div className="ideas">
              {[
                "Hôm nay mình cần làm gì?",
                "Lên kế hoạch tuần này",
                "Chia nhỏ một công việc",
                "Dời việc quá hạn sang ngày mai",
                "Hôm nay mình đã hoàn thành gì?",
              ].map((m, i) => (
                <button
                  key={m}
                  onClick={() => {
                    type(i === 2 ? "Chia nhỏ công việc " : m);
                    document.getElementById("mt-message")?.focus();
                  }}
                >
                  <Sparkles />
                  {m}
                </button>
              ))}
            </div>
          </>
        )}
        {history.map((m, i) => (
          <div className={"bubble " + m.role} key={i}>
            {m.text.split("**").map((s, j) => (j % 2 ? <b key={j}>{s}</b> : s))}
          </div>
        ))}
        {proposal && (
          <Preview
            key={proposal.id}
            proposal={proposal}
            projects={projects}
            busy={busy || !online}
            submit={send}
          />
        )}
        {busy && <small>Miku đang xử lý…</small>}
        {err && (
          <p role="alert" className="danger">
            {err}
          </p>
        )}
        <div ref={end} />
      </div>
      <Keys store={store} />
      <form
        className="line"
        onSubmit={(e) => {
          e.preventDefault();
          send();
        }}
      >
        <input
          disabled={busy}
          id="mt-message"
          maxLength={500}
          placeholder="Nhắn Miku…"
          value={draft}
          onChange={(e) => type(e.target.value)}
        />
        <button
          className="primary"
          title="Gửi"
          disabled={!online || busy || !!proposal || !draft.trim()}
        >
          <Send />
        </button>
      </form>
    </div>
  );
}
