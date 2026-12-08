# Bàn giao checkpoint M1 — chờ reset hạn mức

> **Cập nhật 08/12/2026:** Owner đã yêu cầu tiếp tục với hai AI: Codex giữ kiến trúc/review, DeepSeek phụ trách triển khai và kiểm thử. Chỉ đạo chờ dưới đây là lịch sử; xem AGENTS.md và STATUS.md hiện tại. Khôi phục patch để tiếp tục T2.

Ngày: 07/12/2026. Nhánh: `main` theo chỉ đạo trực tiếp của Owner.

**M1 chưa hoàn thành.** Owner yêu cầu chờ reset hạn mức OpenCode Go và commit phần đã làm. Không tự đổi model hoặc tự đánh dấu module đạt. Hai pane OpenCode đều báo giới hạn sử dụng 5 giờ; giao diện hiển thị reset lúc **00:51 ngày 08/12/2026** theo giờ máy.

## Phần đã lưu

- `83e4e3b`: ghi quyền làm M1 trực tiếp trên `main`; remote đã có nhánh mặc định `main`.
- `6c87376`: khung Cargo workspace, `tutor-core`, Tauri 2, React/TypeScript/Vite, npm scripts, lockfiles và icon. Đây là scaffold, chưa có DB hoặc Ollama trong giao diện.
- `408ca63`: bỏ theo dõi schema do Tauri sinh ra; giữ các file sinh ra tại máy.
- Commit bàn giao này lưu trạng thái, môi trường và **toàn bộ phần T2 viết dở** trong [incomplete-t2.patch](incomplete-t2.patch).

DeepSeek đã viết phần T2; Codex kiểm tra để chuẩn bị checkpoint, không sửa logic sản phẩm. Vì T2 chưa vượt kiểm tra, mã hoạt động được đưa về scaffold `408ca63` trước khi commit. Phần viết dở được bảo toàn trong patch thay vì đưa mã không qua test vào `main`.

Patch gồm thay đổi `Cargo.lock`, `crates/tutor-core/Cargo.toml`, `src/lib.rs` và ba file mới `config.rs`, `db.rs`, `error.rs` trong `crates/tutor-core/src/`. Đã kiểm tra `git apply --reverse --check` trước khi cất phần viết dở và `git apply --check` sau khi trở về scaffold. Có thêm bản sao nguyên file đối chiếu SHA-256 tại `D:\DevTools\Archives\M1-pending-T2-20261207`; manifest nằm trong cùng thư mục. Không cần bản sao ngoài repo để khôi phục từ patch đã commit.

## Kiểm tra và lỗi còn lại

Xem [checkpoint-verification.md](checkpoint-verification.md) để phân biệt kiểm tra scaffold và kiểm tra T2.

T2 trước khi cất:

- `cargo fmt --all -- --check`: **FAIL**, còn chênh lệch định dạng tại `config.rs` và `db.rs`.
- `cargo test -p tutor-core`: **FAIL**, 4 lỗi biên dịch test. Ba lời gọi `expect_err` cần `Database: Debug` (`db.rs` dòng 624, 646, 728 trong bản nháp); `Connection::path()` trả `Option<&str>` nên `map(Path::to_path_buf)` sai kiểu tại dòng 737. Dòng có thể đổi khi sửa định dạng.
- Chưa có kết quả test DB chạy đạt; chưa review hoàn tất T2. Không tự hiểu việc lưu patch là chấp thuận triển khai.
- Lưu ý cho reviewer khi tiếp tục: bản nháp gọi cấu hình WAL trước khi kiểm tra schema mới hơn; cần kiểm thử trường hợp file schema mới dùng journal mode khác để chứng minh không sửa file bị từ chối.

**NOT RUN:** kiểm chứng cửa sổ Tauri thật, kiểm thử QA đầy đủ, sinh nội dung bằng model thật, đo token/giây, độ trễ chữ đầu và RAM. Chưa có CI, `review.md` hoàn tất, tài liệu module tiếng Việt đầy đủ hoặc sign-off. Kế hoạch test vẫn là kế hoạch, không phải báo cáo PASS.

## Môi trường đã xác minh

- Rust/Cargo `1.100.1` chạy từ D; có rustfmt/clippy. Homes, cache npm và thư mục model đều trỏ D trong user environment.
- Build Tools tại `D:\DevTools\VSBuildTools2022`: `vswhere` báo complete/launchable, không cần reboot; một probe Rust đã biên dịch được. Workspace scaffold cũng đã build được.
- Ollama `0.40.21` chạy bằng `D:\DevTools\Ollama\ollama.exe serve`. Startup log tại `D:\DevTools\Logs\ollama-m1.stderr.log` xác nhận `OLLAMA_MODELS=D:\DevTools\OllamaModels`.
- Owner đã cho phép tải model. `qwen3.5:4b` được `/api/tags` xác nhận, digest `d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04`, kích thước `3324173934` byte. Chưa chạy inference.

## Dọn ổ C theo yêu cầu Owner

- Chuyển 473 file setup/log của M1 sang `D:\DevTools\Archives\M1-C-cleanup-20261207`, đối chiếu SHA-256 rồi xóa bản C: `92010735` byte. Đã kiểm tra lại toàn bộ bản sao, không có sai lệch.
- Dọn npm content cache trên C, pip cache (pip báo 3782,8 MB), cache shader NVIDIA và crash dump. File bị khóa được giữ lại. Không xóa ứng dụng hay tài liệu cá nhân.
- Xóa 45 container Docker đã dừng (Docker báo 151,8 MB), sau đó xóa build cache theo yêu cầu bổ sung (Docker báo 3,328 GB). Kiểm tra lại: container = 0, build cache = 0 B; giữ 16 images và 79 volumes. Docker Desktop đã được tắt về trạng thái ban đầu.
- Log tổng hợp nằm tại `D:\DevTools\Logs\cleanup-summary-20261207.json`. Dung lượng trống trên C thay đổi theo hoạt động Windows; lần kiểm tra gần cuối khoảng 20,7 GB, trước dọn khoảng 4,1 GB. Không suy diễn số Docker báo là dung lượng host VHD đã co lại.
- Giữ thành phần dùng chung bắt buộc của Microsoft Build Tools/Windows SDK trên C theo ngoại lệ Owner đã duyệt.

## Cách tiếp tục

1. Owner xác nhận hạn mức/kết nối đã hoạt động trở lại. Đọc AGENTS, spec, thiết kế đã duyệt, STATUS và handoff này.
2. Kiểm tra working tree, pull `main` theo fast-forward; không force-push, không sửa lịch sử cũ.
3. Nạp biến môi trường D theo [environment.md](environment.md). Khôi phục phần viết dở:

   ```powershell
   git apply --check docs/modules/M1/incomplete-t2.patch
   git apply docs/modules/M1/incomplete-t2.patch
   ```

4. DeepSeek sửa các lỗi T2, chạy test thất bại trước/sau sửa và đủ sáu quality checks; cập nhật lockfile nếu cần. Codex review độc lập. Chỉ xóa patch khi nội dung đã được thay bằng commit triển khai hoàn chỉnh và kiểm chứng.
5. Tiếp tục T3–T7 theo thiết kế: `LlmClient`/Ollama, Tauri/UI diagnostics, đo hiệu năng thật, CI, README và tài liệu giải thích module tiếng Việt.
6. Owner đã giao DeepSeek thực thi phần test còn chờ của Gemini; kết quả phải ghi bằng chứng thật, không tự phê duyệt sản phẩm. Codex vẫn review độc lập; sign-off và nghiệm thu cuối cùng thuộc Owner.

Không bắt đầu M2 khi M1 chưa đạt các cổng hoàn thành.
