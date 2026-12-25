# 📝 TodoApp - Full-Stack Rust & Desktop AI Task Manager

![Rust](https://img.shields.io/badge/Rust-Cloudflare_Workers-orange?logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri_v2-Windows_Desktop-24c8db?logo=tauri&logoColor=white)
![React](https://img.shields.io/badge/React_19-TypeScript-61dafb?logo=react&logoColor=black)
![Askama](https://img.shields.io/badge/Askama-SSR-blue)
![HTMX](https://img.shields.io/badge/HTMX-2.0-3366cc)
![TailwindCSS](https://img.shields.io/badge/TailwindCSS-4.3-38bdf8?logo=tailwind-css&logoColor=white)
![Cloudflare D1](https://img.shields.io/badge/Cloudflare_D1-SQLite-f38020?logo=cloudflare&logoColor=white)
![Gemini AI](https://img.shields.io/badge/Google_Gemini-Function_Calling-8e75b2?logo=google&logoColor=white)
![GitHub Actions](https://img.shields.io/badge/GitHub_Actions-CI%2FCD-2088ff?logo=github-actions&logoColor=white)

Ứng dụng quản lý công việc cá nhân đa nền tảng (**Web SSR trên Edge + Windows Desktop Tauri v2**) tích hợp trợ lý ảo **Miku (Gemini AI)**. Web chạy hoàn toàn bằng **Full-stack Rust** (**Askama SSR + HTMX**) trên **Cloudflare Workers + D1** (0ms cold-start), đồng bộ hai chiều với **Desktop App Offline-First** dùng **SQLite cục bộ**.

- 🌐 **Bản Web Live:** https://todoapp-rust.minquan-kun.workers.dev

> Phiên bản Node.js + Express + React + MongoDB + Redis trước đây được lưu nguyên vẹn tại branch [`legacy-node`](https://github.com/MinQuan-kun/TodoApp/tree/legacy-node) (tag `legacy-node-v1`).

---

## 🚀 Tính năng nổi bật

### 1. Quản lý công việc nâng cao (Web + Desktop dùng chung D1)
- **Mức độ ưu tiên (`priority`):** Cao / Trung bình / Thấp với badge màu trực quan.
- **Hạn hoàn thành (`due_at`):** Nhập ngày giờ theo múi giờ local, tự động lọc **Hôm nay**, **Sắp tới (7 ngày)**, và **Quá hạn**.
- **Dự án / Danh mục (`projects`):** Tạo, đổi tên/màu, xoá danh mục; tách task về Inbox an toàn khi xoá danh mục.
- **Thẻ (`tags`):** Gắn nhiều tag cho mỗi công việc (tự động chuẩn hoá, tối đa 8 tag/task) và lọc nhanh theo tag.
- **Tìm kiếm & Sắp xếp:** Tìm nhanh theo tiêu đề, lọc kết hợp trạng thái/ưu tiên/hạn/dự án/tag, sắp xếp theo **Mới nhất**, **Sắp đến hạn**, hoặc **Ưu tiên**.

### 2. Ứng dụng Windows Desktop (Tauri v2 + React + SQLite Offline)
- **Bố cục 3 cột hiện đại:**
  - **Sidebar trái:** Smart Views (Tất cả, Hôm nay, Sắp tới, Quá hạn, Ưu tiên cao, Đã xong), CRUD Dự án, danh sách Tag, trạng thái đồng bộ trực tiếp, Dark/Light mode, đăng xuất.
  - **Workspace giữa:** Thanh thêm nhanh công việc (chọn Priority, Due date, Dự án, Tags), thanh tìm kiếm (`Ctrl+K`), bộ lọc ưu tiên và sắp xếp.
  - **Panel phải:** Chỉnh sửa chi tiết task đang chọn và tab **Chat Miku** giữ lịch sử hội thoại.
- **Offline-First + Sync hai chiều (`POST /api/sync`):** Lưu toàn bộ dữ liệu trong SQLite (`rusqlite` bundled), mọi thao tác khi mất mạng được ghi vào hàng đợi `pending_ops` và tự động đồng bộ LWW (`updated_at`) mỗi 45 giây hoặc ngay khi bấm **Đồng bộ ngay**.
- **Windows System Tray & Single Instance:** Không cho mở trùng cửa sổ; nhấn đóng (`X`) thu gọn xuống khay hệ thống với menu *Mở TodoApp*, *Đồng bộ ngay*, *Thoát hẳn*.

### 3. Trợ lý ảo Miku thông minh (Gemini Function Calling)
- Hỗ trợ tạo, sửa (ưu tiên, hạn, dự án, tag), đánh dấu hoàn thành, liệt kê và xoá task bằng ngôn ngữ tự nhiên tiếng Việt trên cả Web và Desktop.
- Tối ưu lượng token (giới hạn 500 ký tự/lượt, tối đa 4 lượt hội thoại gần nhất, `maxOutputTokens: 260`), tập trung quản lý công việc, giải toán cơ bản/gợi ý nguồn học và không hỗ trợ viết code.

### 4. Zero Cold-Start & Bảo mật
- **Web SSR + JSON API:** Backend Rust (`worker` + `askama`) hỗ trợ đồng thời session cookie `HttpOnly; SameSite=Lax` cho trình duyệt và `Authorization: Bearer <token>` (ký HMAC-SHA256, băm mật khẩu PBKDF2-SHA256) cho Desktop App.
- **Sync Endpoint & Soft Delete:** Dùng `deleted_at` trên cả `tasks` và `projects` để đảm bảo xoá trên thiết bị này sẽ xoá sạch trên thiết bị kia khi sync.

---

## ⚙️ Công nghệ sử dụng

| Thành phần | Công nghệ | Vai trò |
|---|---|---|
| **Backend & Web SSR** | Rust (`worker` `0.10`, `askama` `0.16`, HTMX `2.0`) | Router, SSR HTML, JSON API `/api/*`, sync endpoint `/api/sync` |
| **Desktop App** | Tauri v2 (`src-tauri`) + React 19 + TypeScript + Lucide | Native Windows app, System Tray, IPC commands, 3-pane UI |
| **Local Offline DB** | SQLite (`rusqlite` `0.32` bundled) | Lưu trữ offline & hàng đợi `pending_ops` |
| **Cloud Database** | Cloudflare D1 (SQLite Edge) | Lưu trữ `users`, `projects`, `tasks` với migration SQL |
| **Styling** | Tailwind CSS v4 (`@tailwindcss/cli` & `@tailwindcss/vite`) | Giao diện pastel (Web) & 3-pane Dark/Light UI (Desktop) |
| **AI Assistant** | Google Gemini REST API (`gemini-3.5-flash-lite`) | Trợ lý Miku hỗ trợ Function Calling CRUD task |
| **CI/CD** | GitHub Actions (`ci-cd.yml`, `desktop-release.yml`) | Kiểm thử Web/Worker, auto deploy Cloudflare, đóng gói `.exe`/`.msi` |

---

## 🛠️ Cài đặt & Chạy Local

### A. Backend & Web (Cloudflare Workers)

1. **Yêu cầu:**
   - Rust (`>= 1.91`) kèm target `wasm32-unknown-unknown` và `worker-build`:
     ```bash
     rustup target add wasm32-unknown-unknown
     cargo install worker-build --version 0.10.0 --locked
     ```
   - Node.js `>= 22.0.0` và `npm`.
   > **Lưu ý trên Windows:** Nếu toolchain `x86_64-pc-windows-msvc` thiếu Windows SDK (`kernel32.lib`), cài toolchain GNU (`rustup toolchain install stable-x86_64-pc-windows-gnu` và `rustup target add wasm32-unknown-unknown --toolchain stable-x86_64-pc-windows-gnu`), rồi đặt `$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"`.

2. **Cài dependencies & cấu hình biến môi trường:**
   ```bash
   git clone https://github.com/MinQuan-kun/TodoApp.git
   cd TodoApp
   npm install
   ```
   Tạo file `.dev.vars` dựa trên [.dev.vars.example](.dev.vars.example):
   ```env
   SESSION_SECRET=thay-bang-chuoi-bi-mat-ngau-nhien-it-nhat-32-ky-tu
   GEMINI_API_KEY=your_google_gemini_api_key
   ```

3. **Khởi tạo D1 local & chạy dev server:**
   ```bash
   npm run db:migrate:local
   npm run dev
   ```
   Mở `http://localhost:8787` (`GET /health` để kiểm tra).

4. **Kiểm tra chất lượng code (CI Local):**
   ```bash
   npm run build:css
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   cargo check --target wasm32-unknown-unknown
   ```

---

### B. Ứng dụng Desktop (`desktop/`)

1. **Yêu cầu (Windows):**
   - Node.js `>= 22` và Rust stable (kèm MSVC + Windows SDK cho Tauri bundler khi đóng gói bộ cài trên máy, hoặc dùng MinGW GNU + `windres`/`gcc` khi chạy dev/test).
   - Microsoft Edge WebView2 Runtime (có sẵn trên Windows 10/11).

2. **Cài đặt & chạy Desktop dev mode:**
   ```bash
   cd desktop
   npm install
   npm run tauri dev
   ```
   - Mặc định app kết nối tới `https://todoapp-rust.minquan-kun.workers.dev` (có thể đổi URL server tại màn hình đăng nhập để trỏ về `http://localhost:8787` khi dev local).

3. **Build & kiểm tra Desktop local:**
   ```bash
   # Trong thư mục desktop/
   npm run build

   # Trong thư mục desktop/src-tauri/
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test

   # Đóng gói bộ cài .exe (NSIS) & .msi trên Windows (trong thư mục desktop/)
   npm run tauri build
   ```

---

## ☁️ Hướng dẫn Deploy & Đóng gói bộ cài Windows

### 1. Deploy Web + D1 lên Cloudflare Workers
```bash
npx wrangler login
npm run db:migrate:remote
npx wrangler secret put SESSION_SECRET
npx wrangler secret put GEMINI_API_KEY
npm run deploy
```

### 2. Tự động hoá với GitHub Actions
- **[.github/workflows/ci-cd.yml](.github/workflows/ci-cd.yml):** Kiểm tra `rustfmt`, `clippy`, `cargo test`, `wasm32` và tự động migrate D1 remote + deploy Worker khi push lên `main` (cần cấu hình GitHub Secrets: `CLOUDFLARE_API_TOKEN` và `CLOUDFLARE_ACCOUNT_ID`).
- **[.github/workflows/desktop-release.yml](.github/workflows/desktop-release.yml):**
  - Tự chạy CI (`npm run build`, `cargo fmt --check`, `cargo clippy`, `cargo test`) trên runner `windows-latest` mỗi khi có thay đổi trong `desktop/**`.
  - **Lấy file cài đặt `.exe` / `.msi` không cần cài VS Build Tools ở máy cá nhân:**
    1. Vào **GitHub Repo → Actions → Desktop CI & Windows Release → Run workflow** để build và tải file cài từ **Artifacts** (`todoapp-desktop-windows`).
    2. Hoặc tạo tag phát hành:
       ```bash
       git tag desktop-v2.0.0
       git push origin desktop-v2.0.0
       ```
       Workflow sẽ tự đóng gói bộ cài `.exe` (NSIS) & `.msi` và tạo **Draft GitHub Release**.

---

## 📂 Cấu trúc dự án

```text
TodoApp/
├── .github/workflows/
│   ├── ci-cd.yml                      # CI/CD Cloudflare Workers + D1
│   └── desktop-release.yml            # CI & đóng gói Windows (.exe/.msi) cho Desktop
├── desktop/                           # Ứng dụng Windows Desktop (Tauri v2 + React)
│   ├── public/                        # Logo & hình ảnh Miku đóng gói offline
│   ├── src/
│   │   ├── components/                # AuthScreen, Sidebar, TaskWorkspace, TaskItem, RightPanel
│   │   ├── lib/tauri.ts               # Wrapper gọi Tauri IPC commands
│   │   ├── types/todo.ts
│   │   ├── App.tsx
│   │   └── index.css
│   └── src-tauri/
│       ├── capabilities/default.json
│       ├── icons/                     # Icon Windows (.ico / .png)
│       ├── src/
│       │   ├── commands.rs            # Tauri IPC commands
│       │   ├── db.rs                  # SQLite offline-first + hàng đợi pending_ops
│       │   ├── lib.rs                 # Setup app, Windows System Tray & single-instance
│       │   ├── models.rs
│       │   └── sync.rs                # Sync LWW /api/sync & Miku chat client
│       ├── Cargo.toml
│       └── tauri.conf.json
├── migrations/
│   ├── 0001_init.sql                  # Schema users & tasks ban đầu
│   └── 0002_productivity_upgrade.sql  # Bảng projects + priority, due_at, tags_json, deleted_at
├── public/                            # Static Assets phục vụ qua Cloudflare CDN
├── src/                               # Backend Cloudflare Worker (Rust)
│   ├── ai/gemini.rs                   # Gemini Function Calling (CRUD task kèm priority/project/tag)
│   ├── auth/                          # PBKDF2, HMAC session cookie & Bearer auth middleware
│   ├── db/                            # D1 queries cho users, tasks, projects & LWW sync
│   ├── handlers/                      # SSR HTMX routes + JSON API /api/*
│   ├── styles/app.css                 # Tailwind CSS v4
│   ├── views/mod.rs                   # Askama view structs
│   ├── config.rs
│   └── lib.rs                         # Router chính
├── templates/                         # Askama HTML templates & HTMX partials
├── Cargo.toml
├── package.json
├── wrangler.toml
└── .dev.vars.example
```

---

**Made with 💜 by MinQuan-kun**
