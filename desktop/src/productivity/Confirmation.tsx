import { useLayoutEffect, useRef } from "react";
import { CalendarClock, CheckCheck, LogOut, Trash2, X } from "lucide-react";
import type { Project, Task } from "../types/todo";

export type PendingAction =
  | { kind: "trash" | "complete"; tasks: Task[] }
  | { kind: "schedule"; tasks: Task[]; date: string }
  | { kind: "removeProject"; project: Project }
  | { kind: "logout" };

function details(action: PendingAction) {
  switch (action.kind) {
    case "trash":
      return {
        Icon: Trash2,
        title:
          action.tasks.length === 1
            ? "Đưa công việc vào thùng rác?"
            : `Đưa ${action.tasks.length} công việc vào thùng rác?`,
        message: "Bạn có thể khôi phục công việc trong vòng 30 ngày.",
        label: "Đưa vào thùng rác",
      };
    case "removeProject":
      return {
        Icon: Trash2,
        title: "Xóa danh mục?",
        message: "Các công việc trong danh mục này vẫn được giữ lại.",
        label: "Xóa danh mục",
      };
    case "complete":
      return {
        Icon: CheckCheck,
        title: `Hoàn thành ${action.tasks.length} công việc?`,
        message: "Các công việc đã chọn sẽ được chuyển sang mục Đã xong.",
        label: "Hoàn thành",
      };
    case "schedule":
      return {
        Icon: CalendarClock,
        title: `Đổi hạn cho ${action.tasks.length} công việc?`,
        message: `Hạn mới là ngày ${action.date.split("-").reverse().join("/")}. Giữ nguyên giờ đã đặt và dùng 17:00 cho việc chưa có hạn.`,
        label: "Đổi hạn",
      };
    case "logout":
      return {
        Icon: LogOut,
        title: "Đăng xuất khi chưa đồng bộ?",
        message:
          "Các thay đổi chưa đồng bộ sẽ bị xóa khỏi thiết bị. Hãy hủy và đồng bộ trước nếu bạn muốn giữ lại chúng.",
        label: "Vẫn đăng xuất",
      };
  }
}

export default function Confirmation({
  action,
  cancel,
  accept,
  busy,
}: {
  action: PendingAction;
  cancel: () => void;
  accept: () => void;
  busy: boolean;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const element = dialog.current!;
    element.showModal();
    cancelButton.current?.focus();
    return () => element.close();
  }, []);
  const { Icon, title, message, label } = details(action);
  const subject =
    action.kind === "removeProject"
      ? action.project.name
      : "tasks" in action && action.tasks.length === 1
        ? action.tasks[0].title
        : null;
  const destructive = ["trash", "removeProject", "logout"].includes(
    action.kind,
  );
  return (
    <dialog
      ref={dialog}
      className="mt-confirm"
      aria-labelledby="confirm-title"
      aria-describedby="confirm-message"
      onKeyDown={(event) => event.stopPropagation()}
      onCancel={(event) => {
        event.preventDefault();
        cancel();
      }}
    >
      <div className="line">
        <span className={destructive ? "danger" : "aqua"}>
          <Icon />
        </span>
        <button type="button" aria-label="Đóng" onClick={cancel}>
          <X />
        </button>
      </div>
      <h2 id="confirm-title">{title}</h2>
      <div id="confirm-message">
        {subject && <strong>{subject}</strong>}
        <p>{message}</p>
      </div>
      <footer>
        <button ref={cancelButton} type="button" onClick={cancel}>
          Hủy
        </button>
        <button
          type="button"
          disabled={busy}
          className={destructive ? "primary destructive" : "primary"}
          onClick={accept}
        >
          {label}
        </button>
      </footer>
    </dialog>
  );
}
