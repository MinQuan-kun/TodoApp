# MikuTodo

![Rust](https://img.shields.io/badge/Rust-Cloudflare_Workers-orange?logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri_v2-Windows_Desktop-24c8db?logo=tauri&logoColor=white)
![React](https://img.shields.io/badge/React_19-TypeScript-61dafb?logo=react&logoColor=black)
![Askama](https://img.shields.io/badge/Askama-SSR-blue)
![HTMX](https://img.shields.io/badge/HTMX-2.0-3366cc)
![TailwindCSS](https://img.shields.io/badge/TailwindCSS-4.3-38bdf8?logo=tailwind-css&logoColor=white)
![Cloudflare D1](https://img.shields.io/badge/Cloudflare_D1-SQLite-f38020?logo=cloudflare&logoColor=white)
![Gemini AI](https://img.shields.io/badge/Google_Gemini-Function_Calling-8e75b2?logo=google&logoColor=white)
![GitHub Actions](https://img.shields.io/badge/GitHub_Actions-CI%2FCD-2088ff?logo=github-actions&logoColor=white)

Ứng dụng quản lý công việc cá nhân tiếng Việt cho Web, Windows và Android. Rust, Askama và HTMX phục vụ giao diện cơ bản trên Cloudflare Workers. Không gian làm việc tương tác dùng chung React 19, TypeScript, Lucide và Be Vietnam Pro với Tauri v2. Windows hỗ trợ chỉnh sửa ngoại tuyến qua SQLite và đồng bộ hai chiều với D1.

- 🌐 **Bản Web Live:** https://todoapp-rust.minquan-kun.workers.dev
- [Tải APK Miku Todo 3.1.2 cho Android](https://github.com/MinQuan-kun/MikuTodo/releases/download/android-v3.1.2/TodoApp_3.1.2_android.apk) · Android 8.0 trở lên, cần Internet và WebView được cập nhật. [Hướng dẫn build](mobile/android/README.md)
- **iPhone** · Mở [Miku Todo](https://todoapp-rust.minquan-kun.workers.dev/) trong Safari, chọn **Chia sẻ → Thêm vào Màn hình chính** để dùng bản Web.
- [Tải bộ cài TodoApp cho Windows x64](https://github.com/MinQuan-kun/MikuTodo/releases/latest)

---

## 🚀 Tính năng nổi bật

### MikuTodo

- Nhấn **N** để thêm việc, **Enter** để lưu, **Ctrl+K** để tìm và **Esc** để đóng bảng. Trên điện thoại, dùng nút **+** ở thanh dưới cùng.
- **Hôm nay** đếm việc chưa xong có hạn trong ngày địa phương. Thanh tiến độ tính cả việc đã xong có hạn hôm nay. Bộ lọc ngày tạo độc lập với hạn. **Quá hạn** tính từ thời điểm quá giờ hẹn.
- **Lịch tuần** chạy từ thứ Hai tới Chủ nhật. Kéo thả hoặc dùng ô chọn ngày để giữ giờ hẹn. Việc chưa đặt hạn dùng 17 giờ khi đưa vào lịch. Chỉ những kỳ lặp đã lưu mới xuất hiện.
- Chọn nhiều việc để hoàn thành, đổi hạn hoặc đưa vào thùng rác. Thời hạn khôi phục là 30 ngày. Bản ghi xóa mềm được giữ để đồng bộ với các thiết bị ngoại tuyến.
- **Miku** có thể tổng kết ngày, đề xuất lịch tuần, dời hạn và chia nhỏ việc. Mỗi đề xuất được lưu theo tài khoản trên D1 trong 15 phút, chỉ được xử lý một lần. Người dùng chọn từng mục trước khi áp dụng. Các mục đã thay đổi được bỏ qua. Windows đồng bộ trước khi hỏi và trước, sau khi xác nhận.
- **Pomodoro** lưu trạng thái 25 phút tập trung và 5 phút nghỉ theo tài khoản trên thiết bị. Bắt đầu từng phiên bằng nút trong đồng hồ. Thống kê tuần, tháng, chuỗi ngày và thành tích tính từ thời điểm hoàn thành của các việc còn lưu. Màu nền, chế độ sáng/tối, mật độ và hiệu ứng được lưu trên thiết bị.

### 1. Quản lý công việc nâng cao (Web + Desktop dùng chung D1)
- **Ghi chú chi tiết & Checklist con (`notes`, `subtasks`):** Thêm ghi chú mô tả và các bước checklist con đánh dấu trực tiếp ngay trên từng công việc.
- **Lặp lại định kỳ (`recurrence`):** Hỗ trợ lặp *Hằng ngày / Hằng tuần / Hằng tháng*; khi đánh dấu hoàn thành sẽ tự động tạo công việc cho kỳ kế tiếp.
- **Mức độ ưu tiên (`priority`):** Cao / Trung bình / Thấp với badge màu trực quan.
- **Hạn hoàn thành (`due_at`):** Nhập ngày giờ theo múi giờ local, tự động lọc **Hôm nay**, **Sắp tới**, và **Quá hạn**.
- **Dự án / Danh mục (`projects`) & Thẻ (`tags`):** Tạo/xoá danh mục kèm màu sắc, gắn tối đa 8 tag/task và tìm kiếm cả trong tiêu đề lẫn ghi chú.

### 2. Ứng dụng Windows Desktop (Tauri v2 + React + SQLite Offline)
- **Bố cục 3 cột hiện đại:**
  - **Sidebar trái:** Smart Views (Tất cả, Hôm nay, Sắp tới, Quá hạn, Ưu tiên cao, Đã xong), CRUD Dự án, danh sách Tag, trạng thái đồng bộ, cài đặt Bảo mật, Dark/Light mode, Đăng xuất.
  - **Workspace giữa:** Thanh thêm nhanh công việc (Ưu tiên, Hạn chót, Lặp lại, Danh mục, Tags, Ghi chú & Checklist con), tìm kiếm `Ctrl+K` và sắp xếp.
  - **Panel phải:** Chỉnh sửa chi tiết task đang chọn (kèm checklist con tương tác) và tab **Chat Miku** giữ lịch sử hội thoại.
- **Thông báo Windows khi tới hạn (`due_at`):** Tự động kiểm tra ngầm mỗi 30 giây (kể cả khi thu gọn xuống khay hệ thống) và bắn Windows Toast Notification khi công việc sắp đến hạn (trong vòng 30 phút) hoặc vừa tới hạn, có chống lặp thông báo trong SQLite.
- **Offline-First + Sync hai chiều (`POST /api/sync`):** Lưu toàn bộ dữ liệu trong SQLite (`rusqlite` bundled), mọi thao tác khi mất mạng được ghi vào hàng đợi `pending_ops` và tự động đồng bộ LWW (`updated_at`) mỗi 45 giây hoặc ngay khi bấm **Đồng bộ ngay**.
- **Windows System Tray & Single Instance:** Không cho mở trùng cửa sổ; nhấn đóng (`X`) thu gọn xuống khay hệ thống với menu *Mở TodoApp*, *Đồng bộ ngay*, *Thoát hẳn*.

### 3. Trợ lý ảo Miku thông minh & Tuỳ chọn Gemini Token cá nhân
- Hỗ trợ tạo, sửa (ưu tiên, hạn, lặp lại, ghi chú, checklist con, dự án, tag), đánh dấu hoàn thành, liệt kê và xoá task bằng ngôn ngữ tự nhiên tiếng Việt trên cả Web và Desktop.
- **Tuỳ chọn Gemini API Token:** Người dùng có thể chuyển đổi tức thì ngay trong khung chat Miku giữa **Key hệ thống** (giới hạn tiết kiệm token) và **Key cá nhân (`X-Gemini-Api-Key`)** lưu cục bộ trên từng thiết bị (`localStorage` trên Web, SQLite trên Desktop).

### 4. Zero Cold-Start, Đổi mật khẩu & Mã khôi phục
- **Web SSR + JSON API:** Backend Rust (`worker` + `askama`) hỗ trợ đồng thời session cookie `HttpOnly; SameSite=Lax` cho trình duyệt và `Authorization: Bearer <token>` (HMAC-SHA256 + PBKDF2-SHA256) cho Desktop App.
- **Bảo mật tài khoản:** Khi đăng ký tài khoản sẽ cấp **Mã khôi phục 1 lần** (`XXXX-XXXX-XXXX-XXXX`, lưu hash PBKDF2 trên D1); hỗ trợ **Đổi mật khẩu**, tạo mới mã khôi phục, và **Quên mật khẩu** tự đặt lại bằng Mã khôi phục trên cả Web lẫn Desktop mà không cần SMTP.
- **Sync Endpoint & Soft Delete:** Dùng `deleted_at` trên cả `tasks` và `projects` để đảm bảo xoá trên thiết bị này sẽ xoá sạch trên thiết bị kia khi sync.

---

## ⚙️ Công nghệ sử dụng

| Thành phần | Công nghệ | Vai trò |
|---|---|---|
| **Backend & Web SSR** | Rust (`worker` `0.10`, `askama` `0.16`, HTMX `2.0`) | Router, SSR HTML, JSON API `/api/*`, sync endpoint `/api/sync` |
| **Desktop App** | Tauri v2 (`src-tauri`) + React 19 + TypeScript + Lucide | Native Windows app, System Tray, IPC commands, 3-pane UI |
| **Local Offline DB** | SQLite (`rusqlite` `0.32` bundled) | Lưu trữ offline & hàng đợi `pending_ops` |
| **Cloud Database** | Cloudflare D1 (SQLite Edge) | Lưu trữ `users`, `projects`, `tasks` với migration SQL |
| **Styling** | Tailwind CSS v4 (`@tailwindcss/cli` & `@tailwindcss/vite`) | Giao diện Miku sáng/tối dùng chung trên Web và Windows |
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
   npm test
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

### C. Kiểm thử tích hợp đồng bộ ngoại tuyến

Từ thư mục gốc, chạy Worker cục bộ với D1 thử nghiệm đã áp dụng tất cả migration. Bài kiểm thử tạo tài khoản ngẫu nhiên và dùng hai cơ sở dữ liệu SQLite trong bộ nhớ. Dùng riêng thư mục dữ liệu thử nghiệm để tránh lẫn dữ liệu phát triển.

```bash
npx wrangler d1 migrations apply todoapp-db --local --persist-to .wrangler/v3-test
npx wrangler dev --local --port 8799 --persist-to .wrangler/v3-test
# Trong terminal thứ hai
cargo test --manifest-path desktop/src-tauri/Cargo.toml offline_edits_reach_second_device -- --ignored
```

---

## ☁️ Hướng dẫn Deploy & Đóng gói bộ cài Windows

### 1. Deploy Web + D1 lên Cloudflare Workers

Chạy migration trước khi phát hành Worker 3.0. Migration 0004 tạo bảng đề xuất AI, 0005 lưu thời điểm D1 nhận thay đổi ngoại tuyến riêng với thời điểm sửa. Cập nhật Worker trước khi dùng tính năng Miku của Windows 3.0.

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
       git tag desktop-v3.1.0
       git push origin desktop-v3.1.0
       ```
       Workflow sẽ tự đóng gói bộ cài `.exe` (NSIS) & `.msi` và phát hành trên **GitHub Releases**.

### 3. Cập nhật và gỡ TodoApp trên Windows x64

Từ bản 3.0 trở về trước, thoát hẳn TodoApp và [tải bộ cài mới nhất](https://github.com/MinQuan-kun/TodoApp/releases/latest) một lần. Dùng cùng loại bộ cài đã cài trước đó. Nếu cài lần đầu hãy chọn EXE. Các bản từ 3.1 kiểm tra khi mở ứng dụng, khi kết nối lại mạng và sau mỗi 6 giờ. Nếu kiểm tra thất bại, ứng dụng thử lại sau 15 phút.

- **Cài đặt → Kiểm tra cập nhật** cũng có trong menu chuột phải ở khay hệ thống. TodoApp chỉ tải gói mới hơn từ GitHub Releases của dự án, rồi xác minh chữ ký và phiên bản bằng Tauri. Chọn **Cài và mở lại** hoặc chọn **Thoát hẳn** từ khay hệ thống để cài. Đóng cửa sổ chỉ ẩn ứng dụng. Gói đã tải nằm trong bộ nhớ cho đến khi ứng dụng thoát.
- **Cài đặt → Gỡ cài đặt TodoApp** hoặc menu khay hệ thống mở hộp thoại xác nhận. Lưu và đồng bộ trước khi gỡ. Nếu dùng EXE, giữ ô xóa dữ liệu ở trạng thái bỏ chọn để giữ dữ liệu trên máy. Tài khoản trên máy chủ vẫn còn. Bạn cũng có thể gỡ qua **Cài đặt Windows → Ứng dụng → Ứng dụng đã cài đặt → TodoApp** sau khi thoát ứng dụng.

### 4. Ký và phát hành bản cập nhật

Tăng phiên bản trong `desktop/package.json`, các tệp khóa, `desktop/src-tauri/Cargo.toml` và `tauri.conf.json`. Giữ nguyên identifier, mã nâng cấp MSI và khóa công khai. Tạo tag mới khớp với phiên bản. Mỗi phiên bản dùng một tag riêng. Chỉ ký các bộ cài đã kiểm tra từ quy trình build đáng tin cậy.

Nếu đã cấu hình GitHub Actions Secrets `TAURI_SIGNING_PRIVATE_KEY` và `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` tương ứng, workflow phát hành sẽ tự ký. Nếu giữ khóa riêng trên máy Windows, sau khi GitHub đã xuất bản hai bộ cài, chạy các lệnh sau tại thư mục gốc ở commit được gắn tag. Cần Node.js 22, Rust và các phụ thuộc Desktop. Khóa cục bộ mặc định nằm ở `%USERPROFILE%\.tauri\TodoApp\updater.key` cùng tệp `.pub`. Sao lưu khóa an toàn, tuyệt đối không commit khóa riêng.

```powershell
npm.cmd --prefix desktop ci
node .github/scripts/desktop-update.mjs sign
git add .github/updates/latest.json
git commit -m "Publish signed Windows update manifest"
git push origin main
```

Script đối chiếu tag, kích thước, SHA-256 với GitHub và kiểm tra chữ ký của cả hai gói bằng Tauri. Khi đẩy manifest lên main, [workflow cập nhật](.github/workflows/desktop-update.yml) kiểm tra lại các tệp và đăng hai chữ ký cùng `latest.json` lên Release. Ứng dụng có thể đọc manifest trên main khi tệp trên Release chưa sẵn sàng. Sau khi phát hành, chạy `cargo test --manifest-path desktop/src-tauri/Cargo.toml verify_published_update -- --ignored --nocapture` để tải và xác minh lại hai gói mà không cài. Chữ ký cập nhật của Tauri độc lập với Authenticode của Windows.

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
│   │   ├── components/                # AuthScreen, AccountModal
│   │   ├── productivity/              # Workspace, Planner, Assistant, Editor, Insights, web.tsx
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
│   ├── 0001_init.sql                           # Schema users & tasks ban đầu
│   ├── 0002_productivity_upgrade.sql           # Bảng projects + priority, due_at, tags_json, deleted_at
│   ├── 0003_notes_subtasks_recurrence_auth.sql # Notes, subtasks_json, recurrence, recovery_hash
│   ├── 0004_miku_proposals.sql                 # Đề xuất và chỉ mục lịch tuần
│   └── 0005_sync_receipts.sql                  # Thời điểm nhận dữ liệu ngoại tuyến
├── build-web.mjs                      # Gói giao diện Web và font cục bộ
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
