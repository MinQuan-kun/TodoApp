import React, { useState } from "react";
import { Copy, KeyRound, ShieldCheck, X } from "lucide-react";
import { api } from "@/lib/tauri";
import type { AuthUser } from "@/types/todo";

interface AccountModalProps {
  user: AuthUser;
  onClose: () => void;
  onToast: (msg: string) => void;
}

export const AccountModal: React.FC<AccountModalProps> = ({
  user,
  onClose,
  onToast,
}) => {
  const [curPw, setCurPw] = useState("");
  const [newPw, setNewPw] = useState("");
  const [recPw, setRecPw] = useState("");
  const [generatedCode, setGeneratedCode] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const handleChangePw = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await api.changePassword(curPw, newPw);
      setCurPw("");
      setNewPw("");
      onToast("Đã đổi mật khẩu thành công!");
    } catch (err) {
      setError(typeof err === "string" ? err : "Đổi mật khẩu thất bại.");
    } finally {
      setBusy(false);
    }
  };

  const handleGenRecovery = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const code = await api.regenerateRecovery(recPw);
      setRecPw("");
      setGeneratedCode(code);
      onToast("Đã tạo mã khôi phục mới.");
    } catch (err) {
      setError(typeof err === "string" ? err : "Không thể tạo mã khôi phục.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div role="dialog" aria-modal="true" aria-label="Tài khoản" className="fixed inset-0 z-50 bg-slate-950/50 backdrop-blur-xs flex items-center justify-center p-4">
      <div className="w-full max-w-md max-h-full overflow-auto rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 shadow-2xl p-6 space-y-5">
        <div className="flex items-start justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <div className="size-9 rounded-xl bg-violet-500/15 text-violet-600 dark:text-violet-400 flex items-center justify-center">
              <ShieldCheck className="size-5" />
            </div>
            <div>
              <img src="/img/miku-portrait.webp" alt="Miku" width="44"/><h2 className="text-base font-bold text-slate-800 dark:text-slate-100">
                Tài khoản &amp; Bảo mật
              </h2>
              <p className="text-xs text-slate-500 dark:text-slate-400">
                {user.username} • {user.email}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="size-8 rounded-lg flex items-center justify-center text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
          >
            <X className="size-4" />
          </button>
        </div>

        {error && (
          <div className="rounded-lg border border-red-200 bg-red-50 dark:bg-red-950/50 dark:border-red-900 px-3 py-2 text-xs text-red-600 dark:text-red-400">
            {error}
          </div>
        )}

        {generatedCode && (
          <div className="rounded-xl border border-amber-200 bg-amber-50 dark:bg-amber-950/40 dark:border-amber-800 p-3.5 space-y-2">
            <p className="text-xs font-semibold text-amber-800 dark:text-amber-300">
              Mã khôi phục mới (lưu lại ngay):
            </p>
            <div className="flex items-center justify-between gap-2 bg-white dark:bg-slate-950 px-3 py-2 rounded-lg border border-amber-200 dark:border-amber-800">
              <code className="font-mono text-sm font-bold select-all">
                {generatedCode}
              </code>
              <button
                type="button"
                onClick={() => {
                  navigator.clipboard.writeText(generatedCode);
                  onToast("Đã sao chép mã khôi phục!");
                }}
                className="inline-flex items-center gap-1 text-xs font-semibold text-violet-600 hover:underline cursor-pointer"
              >
                <Copy className="size-3.5" /> Chép
              </button>
            </div>
          </div>
        )}

        <form onSubmit={handleChangePw} className="space-y-2.5 border-t border-slate-200 dark:border-slate-800 pt-4">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-500">
            Đổi mật khẩu
          </h3>
          <input
            type="password"
            required
            value={curPw}
            onChange={(e) => setCurPw(e.target.value)}
            placeholder="Mật khẩu hiện tại"
            className="w-full h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs"
          />
          <input
            type="password"
            required
            minLength={6}
            value={newPw}
            onChange={(e) => setNewPw(e.target.value)}
            placeholder="Mật khẩu mới (ít nhất 6 ký tự)"
            className="w-full h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs"
          />
          <button
            type="submit"
            disabled={busy}
            className="px-4 h-9 rounded-lg text-white text-xs font-semibold cursor-pointer disabled:opacity-50"
            style={{ background: "linear-gradient(135deg, #8b5cf6 0%, #6d28d9 100%)" }}
          >
            Cập nhật mật khẩu
          </button>
        </form>

        <form onSubmit={handleGenRecovery} className="space-y-2.5 border-t border-slate-200 dark:border-slate-800 pt-4">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-500 flex items-center gap-1.5">
            <KeyRound className="size-3.5" /> Tạo mã khôi phục mới
          </h3>
          <input
            type="password"
            required
            value={recPw}
            onChange={(e) => setRecPw(e.target.value)}
            placeholder="Nhập mật khẩu hiện tại để xác nhận"
            className="w-full h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs"
          />
          <button
            type="submit"
            disabled={busy}
            className="px-4 h-9 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-800 text-xs font-semibold hover:bg-slate-50 dark:hover:bg-slate-700 cursor-pointer disabled:opacity-50"
          >
            Tạo / làm mới mã khôi phục
          </button>
        </form>
      </div>
    </div>
  );
};
