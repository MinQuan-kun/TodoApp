# 📝 TodoApp - Full-Stack Rust AI Task Manager

![Rust](https://img.shields.io/badge/Rust-Cloudflare_Workers-orange?logo=rust&logoColor=white)
![Askama](https://img.shields.io/badge/Askama-SSR-blue)
![HTMX](https://img.shields.io/badge/HTMX-2.0-3366cc)
![TailwindCSS](https://img.shields.io/badge/TailwindCSS-4.0-38bdf8?logo=tailwind-css&logoColor=white)
![Cloudflare D1](https://img.shields.io/badge/Cloudflare_D1-SQLite-f38020?logo=cloudflare&logoColor=white)
![Gemini AI](https://img.shields.io/badge/Google_Gemini-Function_Calling-8e75b2?logo=google&logoColor=white)
![GitHub Actions](https://img.shields.io/badge/GitHub_Actions-CI%2FCD-2088ff?logo=github-actions&logoColor=white)

Ứng dụng quản lý công việc cá nhân tích hợp trợ lý ảo **Miku (Gemini AI)**, được nâng cấp và viết lại hoàn toàn bằng **Full-stack Rust** (**Askama SSR + HTMX**) chạy trên **Cloudflare Workers + Cloudflare D1** để đạt **0ms cold-start** (khắc phục hoàn toàn tình trạng phải chờ container khởi động lại khi deploy trên Render Free).

- Link truy cập: https://todoapp-rust.minquan-kun.workers.dev

> Phiên bản Node.js + Express + React + MongoDB + Redis trước đây được lưu nguyên vẹn tại branch [`legacy-node`](https://github.com/MinQuan-kun/TodoApp/tree/legacy-node) (tag `legacy-node-v1`).

---

## 🚀 Tính năng & Nâng cấp nổi bật

- **⚡ Zero Cold-Start trên Edge:** Chạy trực tiếp trên **Cloudflare Workers** (`wasm32-unknown-unknown`) với tệp tĩnh phục vụ từ Cloudflare Static Assets CDN.
- **🦀 Full-Stack Rust (SSR + HTMX):** Render HTML ngay tại Edge bằng **Askama**, cập nhật giao diện từng phần tức thì qua **HTMX** mà không cần tải bundle SPA lớn.
- **🗄️ Cloudflare D1 (SQLite Edge):** Thay thế MongoDB + Redis bằng bảng SQL có đánh index trên `(user_id, created_at)` và `(user_id, status, created_at)` — nhất quán tức thì sau mỗi thao tác.
- **🤖 Trợ lý ảo Miku thông minh hơn (Gemini Function Calling):**
  - Tự động đọc danh sách và thực hiện thao tác giúp người dùng: *“Miku ơi, thêm giúp mình việc ôn tập Rust tối nay”*, *“Đánh dấu xong task đi chợ”*, *“Xoá task cũ giúp mình”*.
  - Sau khi Miku cập nhật dữ liệu trong D1, danh sách công việc trên trang tự động đồng bộ lại qua `HX-Trigger`.
- **🔐 Bảo mật & UX cải tiến:**
  - Phiên đăng nhập sử dụng `HttpOnly; SameSite=Lax` cookie ký **HMAC-SHA256** và băm mật khẩu bằng **WebCrypto PBKDF2-SHA256** (~1ms CPU trên Workers).
  - Bộ lọc thời gian (`Hôm nay`, `Tuần này`, `Tháng này`, `Tất cả`) tự động tính theo múi giờ trình duyệt của người dùng (ví dụ GMT+7) qua cookie `tz_offset`.
  - Hiển thị nút sửa/xoá thuận tiện trên cả thiết bị cảm ứng (mobile) và desktop.

---

## ⚙️ Công nghệ sử dụng

| Thành phần | Công nghệ | Vai trò |
|---|---|---|
| **Backend & SSR** | Rust (`worker` `0.10`, `askama` `0.16`) | Router, xử lý nghiệp vụ, render HTML & partials biên dịch tĩnh |
| **Interactivity & UI** | HTMX `2.0` + Tailwind CSS `4.3` | Cập nhật DOM mượt mà, giao diện pastel & responsive |
| **Database** | Cloudflare D1 (SQLite) | Lưu trữ `users`, `tasks` với SQL migration |
| **Auth & Crypto** | WebCrypto PBKDF2 + HMAC-SHA256 | Băm mật khẩu và ký cookie phiên `HttpOnly` |
| **AI Assistant** | Google Gemini REST API (`gemini-3.5-flash-lite`) | Trợ lý Miku hỗ trợ Function Calling CRUD task |
| **Deploy & CI/CD** | Cloudflare Workers + Wrangler + GitHub Actions | Kiểm thử tự động và triển khai zero cold-start |

---

## 🛠️ Cài đặt & Chạy Local

### 1️⃣ Yêu cầu môi trường
- **Rust** (khuyến nghị `>= 1.91`) kèm target WebAssembly và `worker-build`:
  ```bash
  rustup target add wasm32-unknown-unknown
  cargo install worker-build --version 0.10.0 --locked
  ```
- **Node.js** `>= 22.0.0` và `npm`.

> **Lưu ý trên Windows:** Nếu toolchain `x86_64-pc-windows-msvc` thiếu Windows SDK (`kernel32.lib`), cài thêm toolchain GNU (`rustup toolchain install stable-x86_64-pc-windows-gnu` và `rustup target add wasm32-unknown-unknown --toolchain stable-x86_64-pc-windows-gnu`), sau đó đặt `$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"` trước khi chạy lệnh build/dev.

### 2️⃣ Clone & cài dependencies
```bash
git clone https://github.com/MinQuan-kun/TodoApp.git
cd TodoApp
npm install
```

### 3️⃣ Cấu hình biến môi trường local
Tạo file `.dev.vars` dựa trên [.dev.vars.example](.dev.vars.example):
```env
SESSION_SECRET=thay-bang-chuoi-bi-mat-ngau-nhien-it-nhat-32-ky-tu
GEMINI_API_KEY=your_google_gemini_api_key
```

### 4️⃣ Khởi tạo D1 local & chạy dev server
```bash
npm run db:migrate:local
npm run dev
```
Ứng dụng chạy mặc định tại `http://localhost:8787` (endpoint kiểm tra trạng thái: `GET /health`).

---

## 🧪 Kiểm tra chất lượng code (CI Local)

```bash
npm run build:css
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check --target wasm32-unknown-unknown
```

---

## ☁️ Hướng dẫn Deploy lên Cloudflare Workers

### 1️⃣ Thiết lập lần đầu qua Wrangler CLI
1. Đăng nhập tài khoản Cloudflare:
   ```bash
   npx wrangler login
   ```
2. Tạo database Cloudflare D1:
   ```bash
   npx wrangler d1 create todoapp-db
   ```
   Copy `database_id` được in ra và thay vào trường `database_id` trong [wrangler.toml](wrangler.toml).
3. Chạy migration lên D1 remote và thiết lập Secrets:
   ```bash
   npm run db:migrate:remote
   npx wrangler secret put SESSION_SECRET
   npx wrangler secret put GEMINI_API_KEY
   ```
   *(Có thể tuỳ chọn đổi model Gemini qua biến `GEMINI_MODEL` trong `[vars]` của [wrangler.toml](wrangler.toml), mặc định là `gemini-3.5-flash-lite`.)*
4. Deploy thủ công lần đầu (tuỳ chọn):
   ```bash
   npm run deploy
   ```

### 2️⃣ Kích hoạt Auto-Deploy với GitHub Actions
Workflow [.github/workflows/ci-cd.yml](.github/workflows/ci-cd.yml) gồm 2 job:
- **`ci`** (chạy trên mọi `push` / `pull_request` vào `main`): build CSS, kiểm tra `rustfmt`, `clippy`, chạy `cargo test` và `cargo check --target wasm32-unknown-unknown`.
- **`deploy`** (chạy khi push lên `main` hoặc chạy tay qua `workflow_dispatch`): tự động apply migration D1 remote và deploy Worker + Static Assets khi đã cấu hình đủ `database_id` và secrets.

**Cách thiết lập GitHub Secrets:**
1. Trên **Cloudflare Dashboard → Profile → API Tokens → Create Token** (dùng template *Edit Cloudflare Workers*, đảm bảo có quyền **D1: Edit** và **Workers Scripts: Edit**). Lấy thêm **Account ID** ở trang tổng quan Workers & Pages.
2. Vào **GitHub Repo → Settings → Secrets and variables → Actions → New repository secret**, thêm 2 secrets:
   - `CLOUDFLARE_API_TOKEN`
   - `CLOUDFLARE_ACCOUNT_ID`
3. Commit `database_id` mới trong `wrangler.toml` và push lên `main` — các lần push sau sẽ tự động kiểm thử và deploy hoàn toàn tự động.

---

## 📂 Cấu trúc dự án

```text
TodoApp/
├── .github/workflows/
│   └── ci-cd.yml                 # Pipeline CI/CD (Format, Clippy, Test, D1 Migrate, Deploy)
├── migrations/
│   └── 0001_init.sql             # Schema bảng users, tasks & indexes trên D1
├── public/                       # Static Assets phục vụ qua Cloudflare CDN
│   ├── img/                      # Hình ảnh Miku & trang 404
│   ├── js/miku.js                # Drawer chat Miku, sessionStorage, toast & cookie múi giờ
│   └── favicon.svg
├── src/
│   ├── ai/gemini.rs              # Gemini REST client + Function Calling & format HTML an toàn
│   ├── auth/                     # WebCrypto PBKDF2, HMAC session cookie & middleware
│   ├── db/                       # Truy vấn Cloudflare D1 & tính mốc ngày theo múi giờ
│   ├── handlers/                 # HTTP & HTMX route handlers (auth, tasks, chat)
│   ├── styles/app.css            # Nguồn Tailwind CSS v4 + pastel utilities
│   ├── views/mod.rs              # Structs Askama templates & phân trang
│   ├── config.rs                 # Đọc secrets & biến môi trường Workers
│   └── lib.rs                    # Entrypoint fetch & Router
├── templates/                    # Askama SSR HTML & HTMX partials
│   ├── partials/
│   ├── base.html
│   ├── home.html
│   ├── login.html
│   ├── register.html
│   └── not_found.html
├── Cargo.toml
├── package.json
├── wrangler.toml
└── .dev.vars.example
```

---

**Made with 💜 by MinQuan-kun**
