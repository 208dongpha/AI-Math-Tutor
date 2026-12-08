# Bàn giao AI Math Tutor — M1 chưa hoàn thành

> **Bản lưu lịch sử của lần dừng trước.** Owner đã cho tiếp tục, chuyển công việc sang `main`, sau đó yêu cầu chờ reset hạn mức OpenCode Go và commit phần đang có. Đọc [handoff checkpoint mới](modules/M1/checkpoint-handoff.md) và [STATUS.md](STATUS.md) để tiếp tục đúng trạng thái hiện tại.

Ngày: 07/12/2026.
Người nhận: Owner/Tech Lead và nhân viên tiếp nhận.
Lý do bàn giao: Owner yêu cầu dừng triển khai để nhân viên làm tiếp.

**M1 chưa chạy được và chưa đạt điều kiện hoàn thành. Các agent triển khai đã được yêu cầu dừng; lần kiểm tra sau đó xác nhận agent DeepSeek ở trạng thái `interrupted`. Không tự tiếp tục công việc sau bàn giao.**

## 1. Đọc gì trước

1. [Spec chính thức](spec/AI_TUTOR_SPEC.md): phạm vi, công nghệ, module và tiêu chí hoàn thành.
2. [AGENTS.md](../AGENTS.md): vai trò, quy trình, commit, kiểm thử và bàn giao.
3. [Thiết kế M1](modules/M1/design.md): giao diện giữa các thành phần, dữ liệu, lỗi, 7 nhóm việc và cách kiểm chứng.
4. [Phê duyệt thiết kế](modules/M1/design-approval.md): Owner nhận vai Tech Lead và đã duyệt thiết kế tại commit `0031280`. Không cần chờ Claude duyệt lại để bắt đầu BUILD.
5. [Kế hoạch kiểm thử độc lập](modules/M1/test-plan.md): Gemini soạn từ spec và thiết kế, chưa thực thi.
6. [Môi trường](modules/M1/environment.md) và [trạng thái](STATUS.md): đường dẫn công cụ và giới hạn đã biết.

File `AI_TUTOR_SPEC.md` ở gốc là bản gốc được giữ lại. Bản trong `docs/spec/` đã được kiểm tra khớp từng byte khi khởi tạo. Dùng bản trong `docs/spec/` làm nguồn chính, tránh sửa hai bản theo hai hướng khác nhau.

## 2. Git và mã viết dở

- Thư mục làm việc: `D:\Dongphh\AI-Tutor`.
- Nhánh hiện tại: `feat/m1-foundation`.
- Remote `origin`: `https://github.com/208dongpha/AI-Math-Tutor.git`.
- Lần kiểm tra `git ls-remote --heads origin` khi bàn giao không trả về nhánh nào. Chưa push các commit cục bộ, chưa có PR, chưa merge.
- Nhánh cục bộ ban đầu là `master`. Owner cần quyết định nhánh mặc định/base trước khi mở PR. Agent không được tự push vào `main`.

Các commit trước tài liệu bàn giao:

| Commit | Nội dung |
| --- | --- |
| `c619bbd` | Spec và README ban đầu |
| `0031280` | Thiết kế nền tảng M1 và vị trí spec chính thức |
| `a70004d` | Ghi phê duyệt của Owner/Tech Lead và phân công M1 |
| `bd02795` | Kế hoạch QA độc lập và yêu cầu lưu công cụ/cache/model trên D |

DeepSeek mới tạo các file dưới đây, **còn untracked, chưa nằm trong commit**:

```text
.gitignore
Cargo.toml
eslint.config.js
index.html
package.json
tsconfig.json
vite.config.ts
src/App.tsx
src/main.tsx
src/styles.css
src/test/setup.ts
```

`src/App.tsx` chỉ hiện màn hình thông báo đang dựng nền tảng. Chưa có trạng thái DB hoặc Ollama thực tế. `Cargo.toml` khai báo hai workspace member `crates/tutor-core` và `src-tauri`, nhưng hai thư mục đó chưa được triển khai ở thời điểm bàn giao. Không xem khung hiện tại là một bản app hoạt động.

**Quan trọng khi chuyển việc:** clone remote hoặc checkout các commit sẽ không lấy được các file untracked này. Nhân viên phải tiếp nhận cả thư mục làm việc hiện tại hoặc sao lưu riêng các file trên trước khi chuyển máy. Không chạy `git clean`, `git reset --hard` hoặc ghi đè phần viết dở.

## 3. Phạm vi và quyền đã được Owner quyết định

- Chỉ làm M1: khung desktop, SQLite, `LlmClient`, gọi Ollama, đo hiệu năng, CI và tài liệu. Không bắt đầu M2.
- Owner đang giữ vai Tech Lead, đã duyệt thiết kế và cho phép BUILD. Chưa phê duyệt hoàn thành M1, chưa cho merge.
- Commit theo từng thay đổi hợp lý; dùng Conventional Commits bằng tiếng Anh. Test đi cùng tính năng.
- Chỉ push sau khi các kiểm tra bắt buộc chạy đạt. Không báo test đạt nếu chưa chạy.
- Tài liệu giải thích module cho Owner phải bằng tiếng Việt.
- **Tools, dependency cache và model phải trên D.** Owner cho phép riêng phần dùng chung bắt buộc của Microsoft Build Tools/Windows SDK trên C. Không mở rộng ngoại lệ này thành cài mọi thứ trên C.
- Việc dừng hiện tại là yêu cầu chủ động của Owner, không phải M1 đã xong hay lỗi kỹ thuật đã được giải quyết.

## 4. Môi trường: đã làm gì và còn gì

| Thành phần | Trạng thái thực tế |
| --- | --- |
| Node/npm | Có sẵn trước phiên làm việc; chưa xác minh build frontend |
| Rust/Cargo | Đã kiểm tra chạy từ D: Rust `1.100.1`, Cargo `1.100.1`; có Rustfmt/Clippy |
| Bản sao Rust | Đã đối chiếu SHA-256 từng file: 14 file Cargo và 168 file Rustup. Marker: `D:\DevTools\Rust\migration-verified.txt` |
| Rust cũ trên C | Đã chạy trình gỡ chính thức với homes trên C; trả mã 0 và báo đã gỡ. `.cargo` trên C không còn. `.rustup` trên C còn tồn tại; lần liệt kê cuối không thấy nội dung. Kiểm tra lại trước khi dọn phần còn sót |
| Microsoft C++ Build Tools | Đích cài chính `D:\DevTools\VSBuildTools2022`; phần hệ thống bắt buộc trên C đã được Owner cho phép. Lần kiểm tra cuối `vswhere` trả `isComplete = 0`; chưa xác nhận cài xong |
| Tiến trình bộ cài | Lần kiểm tra cuối còn `setup.exe` PID `22188`, `30556`. Không kết thúc cưỡng bức bộ cài đang sửa hệ thống; kiểm tra/tiếp tục/hủy bằng Visual Studio Installer |
| WebView2 | Đã có sẵn trước khi cài M1 |
| Ollama | Đã cài `0.40.21` ở `D:\DevTools\Ollama`; API cục bộ đã trả phiên bản. Ollama vẫn là dịch vụ nền sau khi dừng agent |
| Thư mục model | User setting trỏ `D:\DevTools\OllamaModels`, nhưng server đang chạy ở lần kiểm tra cuối vẫn dùng `C:\Users\Admin\.ollama\models` |
| Model | `/api/tags` lần cuối trả danh sách rỗng. Chưa tải `qwen3.5:4b`, chưa sinh nội dung, chưa đo tốc độ/RAM |

Các lệnh cài trước đó có file tải tạm và log trên C. Chưa kiểm kê hoặc dọn toàn bộ cache của Windows/Visual Studio. Không tự xóa `Windows Installer`, SDK hay `ProgramData` để giải phóng dung lượng; dùng chức năng chính thức của bộ cài và chỉ dọn file tạm đã xác định không còn được sử dụng.

### Mở PowerShell để tiếp tục trên D

Các tiến trình/editor đang mở có thể vẫn giữ biến môi trường cũ. Dùng cấu hình sau trong shell của dự án; không ghi đè HOME hoặc USERPROFILE:

```powershell
Set-Location -LiteralPath 'D:\Dongphh\AI-Tutor'
$env:CARGO_HOME = 'D:\DevTools\Rust\cargo'
$env:RUSTUP_HOME = 'D:\DevTools\Rust\rustup'
$env:NPM_CONFIG_CACHE = 'D:\DevTools\Caches\npm'
$env:TEMP = 'D:\DevTools\Temp'
$env:TMP = 'D:\DevTools\Temp'
$env:OLLAMA_MODELS = 'D:\DevTools\OllamaModels'
$env:PATH = 'D:\DevTools\Rust\cargo\bin;D:\DevTools\Ollama;' + $env:PATH

cargo --version
rustc --version
rustup component list --installed
```

Chỉ thiết lập `OLLAMA_MODELS` trong shell không đổi cấu hình của một server đã chạy. Nhân viên cần thoát Ollama đúng cách, khởi động lại với biến môi trường trên D rồi kiểm tra cấu hình server thực tế trước khi tải model. Owner đã từng thông báo mở lại app nhưng lần kiểm tra sau đó server vẫn dùng C; không coi thao tác đó là đã giải quyết.

## 5. Kiểm chứng đã thực hiện

Đã thực hiện và có kết quả:

- Đọc spec, thiết kế và quy trình; ghi phê duyệt của Owner.
- Kiểm tra spec bản sao khớp bản gốc.
- Kiểm tra nội dung các commit tài liệu và `git diff --cached --check` trước các commit đã tạo.
- Chạy Rust/Cargo từ D, liệt kê Rustfmt/Clippy.
- Đối chiếu SHA-256 khi chuyển Rust; kiểm tra kết quả trình gỡ Rust trên C.
- Kiểm tra phiên bản/API của Ollama và trạng thái bộ cài Visual Studio.

**Chưa chạy cho sản phẩm M1 (`NOT RUN`):**

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm run build
```

Lý do: triển khai còn dang dở; workspace Rust chưa có đủ các thành viên. Chưa kiểm tra native desktop launch, DB, lỗi Ollama/model, độ trễ phản hồi đầu, token/giây hay RAM đỉnh. CI, QA thực thi và review sản phẩm chưa diễn ra. Kế hoạch test có sẵn là kế hoạch, không phải báo cáo test đạt.

## 6. Thứ tự để nhân viên tiếp tục

1. Sao lưu phần untracked; đọc các file ở mục 1 và kiểm tra `git status`. Giữ nhánh module hiện tại.
2. Kiểm tra Visual Studio Installer: hoàn tất/hủy có kiểm soát bộ cài hiện hữu, không chạy thêm bộ cài cạnh tranh. Chỉ coi toolchain Windows sẵn sàng sau khi `vswhere` báo hoàn tất và một lần biên dịch thật thành công.
3. Nạp biến môi trường trên D. Kiểm tra Rust vẫn chạy sau khi gỡ bản C; kiểm tra PATH/đăng ký công cụ nếu cần. Xác nhận thư mục model của Ollama đang chạy ở D rồi mới tải model theo spec.
4. Rà khung đang có và phiên bản dependency trong `package.json` bằng tài liệu/registry chính thức. Chưa có kết quả cài/build chứng minh các phiên bản này dùng được. Tạo và commit lockfile khi cài dependencies.
5. Thực hiện T1–T7 trong thiết kế: hoàn thiện workspace và Tauri shell; DB; `LlmClient`/Ollama; UI diagnostics; công cụ đo; CI; README và tài liệu tiếng Việt. Không dùng dữ liệu giả để đạt tiêu chí.
6. Thêm test hành vi, chạy đủ sáu kiểm tra và ghi output thật. Kiểm thử không phụ thuộc Ollama thật; tách smoke test/benchmark live.
7. QA thực thi `test-plan.md`, ghi `test-report.md`; reviewer độc lập ghi `review.md`. Sửa và kiểm tra lại lỗi blocker/major.
8. Developer hoàn thiện `docs/vi/M1-nen-tang.md`; Owner nghiệm thu, sign-off và quyết định base branch/PR/merge. Không đánh dấu DONE trước các cổng này.

## 7. Rào cản thao tác tự động đã gặp

- Lệnh dừng/khởi động lại Ollama và lệnh xóa trực tiếp các thư mục Rust trên C từng bị bộ duyệt tự động từ chối vì cần phê duyệt mà cấu hình phiên không cho mở yêu cầu đó.
- Lệnh xóa trực tiếp không được thực hiện. Sau khi xác minh bản sao trên D, trình gỡ Rust chính thức chạy thành công như mô tả trên.
- Không có quyền hoặc sự phê duyệt tự động nào được giả định cho nhân viên tiếp nhận. Các thao tác hệ thống có thể cần xác nhận UAC của người dùng.

Tài liệu này là ảnh chụp trạng thái lúc dừng, không phải xác nhận M1 hoàn thành.
