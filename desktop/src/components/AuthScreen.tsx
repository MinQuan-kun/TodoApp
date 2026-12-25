import React, { useState } from "react";
import { LockKeyhole, Mail, Server, User as UserIcon } from "lucide-react";
import { api } from "@/lib/tauri";
import type { SessionInfo } from "@/types/todo";

interface AuthScreenProps {
  initialServerUrl: string;
  onAuthenticated: (session: SessionInfo) => void;
}

export const AuthScreen: React.FC<AuthScreenProps> = ({
  initialServerUrl,
  onAuthenticated,
}) => {
  const [mode, setMode] = useState<"login" | "register">("login");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [serverUrl, setServerUrl] = useState(initialServerUrl);
  const [showServer, setShowServer] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      const session =
        mode === "login"
          ? await api.login(email, password, serverUrl)
          : await api.register(username, email, password, serverUrl);
      onAuthenticated(session);
    } catch (err) {
      setError(typeof err === "string" ? err : "Xác thực thất bại.");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div
      className="h-screen w-screen flex items-center justify-center p-6"
      style={{
        background:
          "linear-gradient(125deg, #d5c5ff 0%, #a7f3d0 50%, #f1f5f9 100%)",
      }}
    >
      <div className="w-full max-w-md rounded-2xl bg-white/95 dark:bg-slate-900/95 backdrop-blur-md shadow-2xl border border-white/60 dark:border-slate-800 p-8 space-y-6">
        <div className="text-center space-y-2">
          <img
            src="/favicon.svg"
            alt="TodoApp Logo"
            className="size-14 mx-auto rounded-2xl shadow-md"
          />
          <h1 className="text-2xl font-extrabold text-slate-800 dark:text-slate-100">
            {mode === "login" ? "TodoApp Desktop" : "Tạo tài khoản mới"}
          </h1>
          <p className="text-sm text-slate-500 dark:text-slate-400">
            Đồng bộ công việc trực tiếp với Cloudflare D1 & làm việc Offline.
          </p>
        </div>

        {error && (
          <div className="rounded-lg border border-red-200 bg-red-50 dark:bg-red-950/50 dark:border-red-900 px-3.5 py-2.5 text-sm text-red-600 dark:text-red-400">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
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

          <div className="space-y-1">
            <label className="text-xs font-semibold text-slate-600 dark:text-slate-300">
              Mật khẩu
            </label>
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
              : "Đăng Ký & Đồng Bộ"}
          </button>
        </form>

        <p className="text-center text-xs text-slate-500 dark:text-slate-400">
          {mode === "login" ? "Chưa có tài khoản?" : "Đã có tài khoản?"}{" "}
          <button
            type="button"
            onClick={() => {
              setMode(mode === "login" ? "register" : "login");
              setError(null);
            }}
            className="text-violet-600 dark:text-violet-400 font-semibold hover:underline cursor-pointer"
          >
            {mode === "login" ? "Đăng ký ngay" : "Đăng nhập"}
          </button>
        </p>
      </div>
    </div>
  );
};
