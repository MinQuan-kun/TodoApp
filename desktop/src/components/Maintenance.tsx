import { useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Download, PackageMinus, RefreshCw, X } from "lucide-react";

const enabled = isTauri() && navigator.userAgent.includes("Windows");
const request = (action: string) => window.dispatchEvent(new Event(action));

export function MaintenanceControls() {
  const [version, setVersion] = useState("");
  useEffect(() => {
    if (enabled) void getVersion().then(setVersion);
  }, []);
  if (!enabled) return null;
  return (
    <>
      <small style={{ color: "var(--sub)" }}>TodoApp Desktop {version}</small>
      <button onClick={() => request("update")}>
        <RefreshCw />
        Kiểm tra cập nhật
      </button>
      <button className="danger" onClick={() => request("uninstall")}>
        <PackageMinus />
        Gỡ cài đặt TodoApp
      </button>
    </>
  );
}

export function Maintenance() {
  const [message, setMessage] = useState("");
  const [ready, setReady] = useState("");
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let checking = false;
    let manual = false;
    let announced = "";
    let timer: number;
    const check = async (requested = false) => {
      if (requested) {
        manual = true;
        setMessage("Đang kiểm tra và tải bản mới nếu có…");
      }
      if (checking) return;
      checking = true;
      window.clearTimeout(timer);
      let retry = false;
      try {
        const version = await invoke<string | null>("check_update");
        if (!active) return;
        if (version) {
          if (!manual && announced === version) return;
          announced = version;
          setReady(version);
          setMessage(
            "Hãy lưu công việc trước khi cài. TodoApp sẽ tự cập nhật khi bạn chọn “Thoát hẳn” ở khay hệ thống.",
          );
        } else if (manual) setMessage("Bạn đang dùng bản TodoApp mới nhất.");
      } catch (error) {
        retry = true;
        if (manual && active) setMessage(String(error));
      } finally {
        manual = checking = false;
        if (active)
          timer = window.setTimeout(check, retry ? 900_000 : 21_600_000);
      }
    };
    const update = () => void check(true);
    const reconnect = () => void check();
    const uninstall = () => dialog.current?.showModal();
    const actions = listen<string>("maintenance", ({ payload }) => {
      if (active) payload === "uninstall" ? uninstall() : update();
    });
    const errors = listen<string>("maintenance-error", ({ payload }) => {
      if (active) {
        announced = "";
        setReady("");
        setMessage(payload);
        window.clearTimeout(timer);
        timer = window.setTimeout(check, 900_000);
      }
    });
    timer = window.setTimeout(check, 3500);
    window.addEventListener("online", reconnect);
    window.addEventListener("update", update);
    window.addEventListener("uninstall", uninstall);
    return () => {
      active = false;
      window.clearTimeout(timer);
      window.removeEventListener("online", reconnect);
      window.removeEventListener("update", update);
      window.removeEventListener("uninstall", uninstall);
      void actions.then((off) => off());
      void errors.then((off) => off());
    };
  }, []);
  if (!enabled) return null;
  return (
    <>
      {message && (
        <aside className="maintenance-card" role="status">
          <button
            className="dismiss"
            aria-label="Đóng thông báo"
            onClick={() => setMessage("")}
          >
            <X size={16} />
          </button>
          <strong>
            {ready ? "TodoApp " + ready + " đã sẵn sàng" : "Cập nhật TodoApp"}
          </strong>
          <p>{message}</p>
          {ready && (
            <div>
              <button onClick={() => setMessage("")}>Khi thoát</button>
              <button
                className="install"
                onClick={() =>
                  void invoke("install_update").catch((error) => {
                    setReady("");
                    setMessage(String(error));
                  })
                }
              >
                <Download size={15} />
                Cài và mở lại
              </button>
            </div>
          )}
        </aside>
      )}
      <dialog
        className="maintenance-card"
        aria-labelledby="remove-title"
        ref={dialog}
      >
        <strong id="remove-title">Gỡ cài đặt TodoApp?</strong>
        <p>
          Hãy lưu và đồng bộ công việc trước khi tiếp tục. TodoApp sẽ thoát và
          mở trình gỡ của Windows. Nếu danh sách ứng dụng hiện ra, hãy chọn
          TodoApp → Gỡ cài đặt.
        </p>
        <p>
          Để giữ công việc chưa đồng bộ, hãy bỏ chọn mục xóa dữ liệu ứng dụng.
          Tài khoản trên máy chủ vẫn được giữ.
        </p>
        <div>
          <button autoFocus onClick={() => dialog.current?.close()}>
            Hủy
          </button>
          <button
            className="remove"
            onClick={() => {
              dialog.current?.close();
              void invoke("uninstall").catch((error) =>
                setMessage(String(error)),
              );
            }}
          >
            Thoát và mở trình gỡ
          </button>
        </div>
      </dialog>
    </>
  );
}
