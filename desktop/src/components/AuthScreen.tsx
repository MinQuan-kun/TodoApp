import React, { useState } from "react";
import { Copy, KeyRound, LockKeyhole, Mail, Server, User as UserIcon } from "lucide-react";
import { api } from "@/lib/tauri";
import type { RegisterSessionInfo, SessionInfo } from "@/types/todo";

interface AuthScreenProps {
  initialServerUrl: string;
  onAuthenticated: (session: SessionInfo) => void;
}

export const AuthScreen: React.FC<AuthScreenProps> = ({
  initialServerUrl,
  onAuthenticated,
}) => {
  const [mode, setMode] = useState<"login" | "register" | "forgot">("login");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [recoveryInput, setRecoveryInput] = useState("");
  const [serverUrl, setServerUrl] = useState(initialServerUrl);
  const [showServer, setShowServer] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pendingReg, setPendingReg] = useState<RegisterSessionInfo | null>(null);
  const [rotatedCode, setRotatedCode] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [loading, setLoading] = useState(false);

  const copyCode = async (code: string) => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard API unavailable
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    setLoading(true);
    try {
      if (mode === "login") {
        const session = await api.login(email, password, serverUrl);
        onAuthenticated(session);
      } else if (mode === "register") {
        const reg = await api.register(username, email, password, serverUrl);
        if (reg.recovery_code) {
          setPendingReg(reg);
        } else {
          onAuthenticated(reg.session);
        }
      } else {
        const nextCode = await api.resetPassword(
          email,
          recoveryInput,
          password,
          serverUrl
        );
        setRotatedCode(nextCode);
        setNotice("Đặt lại mật khẩu thành công! Lưu mã khôi phục mới ở bên dưới.");
      }
    } catch (err) {
      setError(typeof err === "string" ? err : "Xác thực thất bại.");
    } finally {
      setLoading(false);
    }
  };

  if (pendingReg && pendingReg.recovery_code) {
    return (
      <div
        className="h-screen w-screen flex items-center justify-center p-6"
        style={{
          background:
            "linear-gradient(125deg, #d5c5ff 0%, #a7f3d0 50%, #f1f5f9 100%)",
        }}
      >
        <div className="w-full max-w-md rounded-2xl bg-white/95 dark:bg-slate-900/95 backdrop-blur-md shadow-2xl border border-white/60 dark:border-slate-800 p-8 space-y-5 text-center">
          <img src="/favicon.svg" alt="TodoApp" className="size-12 mx-auto rounded-xl shadow" />
          <h1 className="text-xl font-extrabold text-slate-800 dark:text-slate-100">
            Lưu Mã Khôi Phục Tài Khoản
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400">
            Dùng mã này để đặt lại mật khẩu nếu lỡ quên (chỉ hiển thị 1 lần sau khi đăng ký).
          </p>
          <div className="p-4 rounded-xl bg-amber-50 dark:bg-amber-950/40 border border-amber-200 dark:border-amber-800 space-y-2">
            <code className="block text-base font-mono font-bold tracking-wider text-slate-900 dark:text-amber-200 select-all">
              {pendingReg.recovery_code}
            </code>
            <button
              type="button"
              onClick={() => copyCode(pendingReg.recovery_code!)}
              className="inline-flex items-center gap-1.5 px-3 py-1 rounded-md bg-white dark:bg-slate-800 border border-amber-300 dark:border-amber-700 text-xs font-semibold text-amber-800 dark:text-amber-300 cursor-pointer"
            >
              <Copy className="size-3.5" /> {copied ? "Đã sao chép!" : "Sao chép mã"}
            </button>
          </div>
          <button
            type="button"
            onClick={() => onAuthenticated(pendingReg.session)}
            className="w-full h-11 rounded-lg text-white font-semibold text-sm shadow-md cursor-pointer"
            style={{ background: "linear-gradient(135deg, #8b5cf6 0%, #6d28d9 100%)" }}
          >
            Tôi đã lưu, vào TodoApp →
          </button>
        </div>
      </div>
    );
  }

  return (
    <div
      className="h-screen w-screen flex items-center justify-center p-6"
      style={{
        background:
          "linear-gradient(125deg, #d5c5ff 0%, #a7f3d0 50%, #f1f5f9 100%)",
      }}
    >
      <div className="w-full max-w-md rounded-2xl bg-white/95 dark:bg-slate-900/95 backdrop-blur-md shadow-2xl border border-white/60 dark:border-slate-800 p-8 space-y-5">
        <div className="text-center space-y-2">
          <img
            src="/favicon.svg"
            alt="TodoApp Logo"
            className="size-14 mx-auto rounded-2xl shadow-md"
          />
          <h1 className="text-2xl font-extrabold text-slate-800 dark:text-slate-100">
            {mode === "login"
              ? "TodoApp Desktop"
              : mode === "register"
              ? "Tạo tài khoản mới"
              : "Đặt lại mật khẩu"}
          </h1>
          <p className="text-sm text-slate-500 dark:text-slate-400">
            {mode === "forgot"
              ? "Nhập Email cùng Mã khôi phục để đặt mật khẩu mới."
              : "Đồng bộ công việc trực tiếp với Cloudflare D1 & làm việc Offline."}
          </p>
        </div>

        {error && (
          <div className="rounded-lg border border-red-200 bg-red-50 dark:bg-red-950/50 dark:border-red-900 px-3.5 py-2.5 text-sm text-red-600 dark:text-red-400">
            {error}
          </div>
        )}

        {notice && (
          <div className="rounded-lg border border-emerald-200 bg-emerald-50 dark:bg-emerald-950/50 dark:border-emerald-800 px-3.5 py-2.5 text-xs text-emerald-700 dark:text-emerald-300 space-y-2">
            <p className="font-semibold">{notice}</p>
            {rotatedCode && (
              <div className="flex items-center justify-between gap-2 bg-white dark:bg-slate-900 p-2 rounded border border-emerald-200 dark:border-emerald-800">
                <code className="font-mono font-bold select-all">{rotatedCode}</code>
                <button
                  type="button"
                  onClick={() => copyCode(rotatedCode)}
                  className="text-xs font-semibold text-violet-600 hover:underline cursor-pointer"
                >
                  {copied ? "Đã chép" : "Sao chép"}
                </button>
              </div>
            )}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-3.5">
          {mode === "register" && (
            <div className="space-y-1">
              <label className="text-xs font-semibold text-slate-600 dark:text-slate-300">
                Tên người dùng
              </label>
              <div className="relative">
                <UserIcon className="size-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  required
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="Tên hiển thị"
                  className="w-full h-10 pl-9 pr-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
                />
              </div>
            </div>
          )}

          <div className="space-y-1">
            <label className="text-xs font-semibold text-slate-600 dark:text-slate-300">
              Email
            </label>
            <div className="relative">
              <Mail className="size-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="email"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="Email của bạn"
                className="w-full h-10 pl-9 pr-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
              />
            </div>
          </div>

          {mode === "forgot" && (
            <div className="space-y-1">
              <label className="text-xs font-semibold text-slate-600 dark:text-slate-300">
                Mã khôi phục
              </label>
              <div className="relative">
                <KeyRound className="size-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  required
                  value={recoveryInput}
                  onChange={(e) => setRecoveryInput(e.target.value)}
                  placeholder="XXXX-XXXX-XXXX-XXXX"
                  className="w-full h-10 pl-9 pr-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 font-mono uppercase text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
                />
              </div>
            </div>
          )}

          <div className="space-y-1">
            <div className="flex items-center justify-between">
              <label className="text-xs font-semibold text-slate-600 dark:text-slate-300">
                {mode === "forgot" ? "Mật khẩu mới (ít nhất 6 ký tự)" : "Mật khẩu"}
              </label>
              {mode === "login" && (
                <button
                  type="button"
                  onClick={() => {
                    setMode("forgot");
                    setError(null);
                    setNotice(null);
                    setPassword("");
                  }}
                  className="text-xs text-violet-600 dark:text-violet-400 hover:underline font-medium cursor-pointer"
                >
                  Quên mật khẩu?
                </button>
              )}
            </div>
            <div className="relative">
              <LockKeyhole className="size-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="password"
                required
                minLength={6}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="••••••••"
                className="w-full h-10 pl-9 pr-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-2 focus:ring-violet-400"
              />
            </div>
          </div>

          <div>
            <button
              type="button"
              onClick={() => setShowServer((v) => !v)}
              className="inline-flex items-center gap-1.5 text-xs text-slate-500 hover:text-violet-600 cursor-pointer"
            >
              <Server className="size-3.5" />
              {showServer ? "Ẩn cấu hình Server" : "Tuỳ chỉnh Server đồng bộ"}
            </button>
            {showServer && (
              <input
                type="url"
                required
                value={serverUrl}
                onChange={(e) => setServerUrl(e.target.value)}
                placeholder="https://todoapp-rust.minquan-kun.workers.dev"
                className="mt-2 w-full h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-slate-700 dark:text-slate-200 focus:outline-none focus:ring-2 focus:ring-violet-400"
              />
            )}
          </div>

          <button
            type="submit"
            disabled={loading}
            className="w-full h-11 rounded-lg text-white font-semibold text-sm shadow-md hover:opacity-95 active:scale-[0.99] transition cursor-pointer disabled:opacity-60"
            style={{
              background: "linear-gradient(135deg, #8b5cf6 0%, #6d28d9 100%)",
            }}
          >
            {loading
              ? "Đang xử lý..."
              : mode === "login"
              ? "Đăng Nhập"
              : mode === "register"
              ? "Đăng Ký & Đồng Bộ"
              : "Đặt Lại Mật Khẩu"}
          </button>
        </form>

        <div className="text-center text-xs text-slate-500 dark:text-slate-400 space-x-2">
          {mode === "forgot" ? (
            <button
              type="button"
              onClick={() => {
                setMode("login");
                setError(null);
              }}
              className="text-violet-600 dark:text-violet-400 font-semibold hover:underline cursor-pointer"
            >
              ← Quay lại Đăng nhập
            </button>
          ) : (
            <>
              <span>{mode === "login" ? "Chưa có tài khoản?" : "Đã có tài khoản?"}</span>
              <button
                type="button"
                onClick={() => {
                  setMode(mode === "login" ? "register" : "login");
                  setError(null);
                  setNotice(null);
                }}
                className="text-violet-600 dark:text-violet-400 font-semibold hover:underline cursor-pointer"
              >
                {mode === "login" ? "Đăng ký ngay" : "Đăng nhập"}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
