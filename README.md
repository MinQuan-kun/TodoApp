# 📝 TodoApp - Full-Stack Rust AI Task Manager

![Rust](https://img.shields.io/badge/Rust-Cloudflare_Workers-orange?logo=rust&logoColor=white)
![Askama](https://img.shields.io/badge/Askama-SSR-blue)
![HTMX](https://img.shields.io/badge/HTMX-2.0-3366cc)
![TailwindCSS](https://img.shields.io/badge/TailwindCSS-4.0-38bdf8?logo=tailwind-css&logoColor=white)
![Cloudflare D1](https://img.shields.io/badge/Cloudflare_D1-SQLite-f38020?logo=cloudflare&logoColor=white)
![Gemini AI](https://img.shields.io/badge/Google_Gemini-Function_Calling-8e75b2?logo=google&logoColor=white)

Ứng dụng quản lý công việc cá nhân viết lại hoàn toàn bằng **Full-stack Rust** (SSR với **Askama + HTMX**), triển khai trực tiếp trên **Cloudflare Workers + Cloudflare D1** để đạt **0ms cold-start** (không còn phải chờ đánh thức server như Render Free).

> Phiên bản Node.js + React + MongoDB + Redis trước đây được lưu nguyên vẹn tại branch/tag `legacy-node` (`legacy-node-v1`).

---

## 🚀 Điểm nâng cấp nổi bật

- **⚡ Zero Cold-Start trên Edge:** Chạy trực tiếp trên **Cloudflare Workers** (`wasm32-unknown-unknown`) với Static Assets phục vụ qua CDN toàn cầu.
- **🦀 Full-Stack Rust (SSR + HTMX):** Không cần tải bundle React lớn hay đợi SPA hydrate — HTML render ngay từ Worker bằng **Askama**, tương tác tức thì qua **HTMX**.
- **🗄️ Cloudflare D1 (SQLite Edge):** Thay thế MongoDB + Redis bằng truy vấn D1 có SQL index, nhất quán tức thì khi thêm/sửa/xoá.
- **🤖 Trợ lý Miku AI (Gemini Function Calling):** Miku không chỉ xem danh sách công việc mà có thể **tự tạo, đánh dấu hoàn thành, đổi tên và xoá task** ngay trong khung chat, sau đó tự động đồng bộ lại danh sách công việc qua `HX-Trigger`.
- **🔐 Bảo mật & UX thực tế:**
  - Phiên đăng nhập dùng `HttpOnly; SameSite=Lax` cookie ký HMAC-SHA256 và băm mật khẩu bằng **WebCrypto PBKDF2-SHA256** (~1ms CPU).
  - Bộ lọc ngày (`Hôm nay`, `Tuần này`, `Tháng này`, `Tất cả`) tự động nhận diện múi giờ trình duyệt (như GMT+7).
  - Nút sửa/xoá hiển thị thuận tiện trên cả màn hình cảm ứng (mobile) lẫn desktop.

---

## 🛠️ Phát triển Local

### 1️⃣ Yêu cầu môi trường
- Rust (`wasm32-unknown-unknown` target) + `worker-build` (`0.10.0`)
- Node.js `>= 22.0.0` (đã cấu hình với `wrangler`)

### 2️⃣ Cấu hình biến môi trường local
Tạo file `.dev.vars` từ mẫu [.dev.vars.example](.dev.vars.example):
```env
SESSION_SECRET=thay-bang-chuoi-bi-mat-ngau-nhien-it-nhat-32-ky-tu
GEMINI_API_KEY=your_google_gemini_api_key
```

### 3️⃣ Cài dependencies, chạy D1 migration và khởi động dev server
```bash
npm install
npm run db:migrate:local
npm run dev
```

---

## ☁️ Deploy lên Cloudflare Workers

### 1️⃣ Thiết lập lần đầu
1. Đăng nhập Cloudflare CLI:
   ```bash
   npx wrangler login
   ```
2. Tạo D1 Database và cập nhật `database_id` vào `wrangler.toml`:
   ```bash
   npx wrangler d1 create todoapp-db
   ```
3. Áp dụng migration lên D1 remote & thiết lập secrets:
   ```bash
   npm run db:migrate:remote
   npx wrangler secret put SESSION_SECRET
   npx wrangler secret put GEMINI_API_KEY
   ```
4. Deploy thủ công:
   ```bash
   npm run deploy
   ```

### 2️⃣ Tự động Deploy qua GitHub Actions
Workflow [.github/workflows/ci-cd.yml](.github/workflows/ci-cd.yml) tự động chạy:
- **CI** (`push` / `pull_request` vào `main`): `npm run build:css`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo check --target wasm32-unknown-unknown`.
- **CD** (sau khi CI xanh trên `main`, khi đã điền `database_id` thật và cấu hình Secrets): chạy `wrangler d1 migrations apply todoapp-db --remote` và `wrangler deploy`.
- Cần thêm 2 Repository Secrets trên GitHub:
  - `CLOUDFLARE_API_TOKEN`
  - `CLOUDFLARE_ACCOUNT_ID`

---

## 📂 Cấu trúc dự án

```text
TodoApp/
├── .github/workflows/ci-cd.yml  # CI/CD tự động kiểm tra & deploy lên Cloudflare
├── Cargo.toml                    # Dependencies Rust (worker, askama, hmac, sha2, chrono...)
├── package.json                  # Script Tailwind CSS v4 & Wrangler CLI
├── wrangler.toml                 # Cấu hình Worker, D1 binding, Static Assets
├── migrations/0001_init.sql      # Schema bảng users & tasks + indexes
├── public/                       # Static assets (CSS build, htmx.min.js, miku.js, img/)
├── templates/                    # Askama HTML templates & HTMX partials
└── src/
    ├── lib.rs                    # Entrypoint fetch & Router
    ├── config.rs                 # Đọc secrets & biến môi trường
    ├── auth/                     # WebCrypto PBKDF2, HMAC session token & middleware
    ├── db/                       # D1 queries & timezone date filter
    ├── ai/                       # Gemini REST API + Function Calling cho Miku
    ├── handlers/                 # HTTP & HTMX route handlers
    └── views/                    # Askama view structs & pagination helper
```
