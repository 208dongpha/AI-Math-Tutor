# AI Math Tutor: đặc tả v2 (dành cho AI agent triển khai)

Đây là **tài liệu duy nhất** để triển khai. Nó thay thế spec v1 và bản proposal nâng cấp.

## 1. Mục tiêu
App desktop chạy trên máy người dùng, dạy **Toán**, chương đầu là **đạo hàm một biến**. Giá trị cốt lõi: biết người học sai ở đâu, kiến thức nền nào có thể đang thiếu, và dạy lại bằng tài liệu của chính họ.

- Người làm: một sinh viên, đưa vào CV. Tiến độ tính theo module, không theo tuần.
- Máy đích: AMD Ryzen 5, 16 GB RAM, 512 GB ổ đĩa, giả định chỉ chạy CPU. Windows trước.

**Không làm:** đăng nhập, cloud, fine-tune, multi-agent, RL, Neo4j, symbolic engine tự viết, Q-matrix, graph-guided RAG, chữ viết tay, PDF scan, chương toán thứ hai.

## 2. Công nghệ
| Phần | Lựa chọn |
|---|---|
| App | Tauri 2.x (không dùng 3.0 alpha), React, TypeScript, Vite |
| Lõi | Rust |
| LLM và đọc ảnh | Ollama, `qwen3.5:4b` (mặc định), `qwen3.5:9b` (tùy chọn) |
| Embedding | `bge-m3` qua Ollama |
| DB | SQLite (`rusqlite`), FTS5, WAL |
| Toán | `exmex` 0.21 với feature `partial` |
| PDF | `pdf-extract` |
| MCP | FastMCP (Python), gọi `tutor-cli` |
| Công thức | KaTeX |

Đọc tài liệu đúng phiên bản trước khi dùng API.

**Đã thử:** `exmex` 0.21.0 đạo hàm đúng (đối chiếu sai phân tại x = 0.7) với lũy thừa, `sqrt`, `sin`, `cos`, `tan`, `exp`, `ln`, tích, thương, hàm hợp. Nó **không hiểu phép nhân ẩn** (`2x` báo lỗi), nên cần bước chuẩn hóa đầu vào.

## 3. Kiến trúc
```
ai-tutor/
  crates/tutor-core/   # llm, math, graph, mastery, diagnose, session, rag, db
  crates/tutor-cli/    # nhận lệnh + JSON qua stdin, trả JSON qua stdout
  mcp/server.py        # FastMCP (stdio)
  src-tauri/           # lớp mỏng gọi tutor-core
  src/                 # React
  content/derivatives.json
  eval/
```
- `tutor-core` không phụ thuộc Tauri. LLM nằm sau trait `LlmClient` để test bằng bản giả.
- Giao diện không gọi Ollama trực tiếp.
- **Rust quyết định** đúng sai, mastery, bước tiếp theo. **LLM chỉ** diễn đạt gợi ý, giải thích, trả lời tra cứu và đọc ảnh.
- App không cần Python. Python chỉ cần cho MCP.
- App và CLI dùng chung một đường dẫn DB (cấu hình được).

## 4. Bộ chấm toán
**Đầu vào:** chuẩn hóa (phép nhân ẩn, `**`, dấu phẩy thập phân), chỉ cho biến và hàm trong danh sách, giới hạn độ dài và độ sâu. Hiện công thức đã hiểu bằng KaTeX để người học xác nhận.

**Kiểm tra:** so đáp án với `f'(x)` tại 20 điểm lấy ngẫu nhiên có seed, trong khoảng mà bài tập khai báo; sai số tuyệt đối và tương đối.

**Verdict:**
- `Verified { evidence: Numeric }`: khớp ở mọi điểm hợp lệ, tối thiểu 8 điểm.
- `Incorrect { counterexample }`: có điểm lệch rõ.
- `Unverified { reason }`: không phân tích được hoặc không đủ điểm.

`Verified` nghĩa là khớp số học, **không phải chứng minh**. Giao diện và tài liệu không được nói khác.

**Nhập có hướng dẫn** (thay cho chấm từng bước tự do):
- Tích, thương: nhập `u`, `v`, `u'`, `v'`, kết quả.
- Hàm hợp: nhập hàm ngoài `h(t)`, hàm trong `g(x)`, `h'(t)`, `g'(x)`, kết quả.

Kiểm tra phép tách bằng cách ghép lại phải bằng `f` (chấp nhận mọi cách tách đúng, không so chuỗi), rồi kiểm tra từng đạo hàm theo cách tách của người học.

## 5. Phân loại lỗi
| ID | Lỗi | Concept |
|---|---|---|
| E1 | Quên đạo hàm hàm trong | quy tắc chuỗi |
| E2 | Sai quy tắc tích hoặc thương | tích, thương |
| E3 | Sai dấu đạo hàm lượng giác | đạo hàm lượng giác |
| E4 | Sai quy tắc lũy thừa | quy tắc lũy thừa |

Mỗi mẫu bài khai báo sẵn **đáp án sai điển hình** cho từng lỗi. Đáp án người học khớp số với mẫu nào thì tạo **giả thuyết** lỗi đó. Khớp nhiều mẫu thì giữ tất cả; không khớp thì `Unknown`. Một đáp án sai không đủ để kết luận.

## 6. Đồ thị tiên quyết, mastery, chẩn đoán
`content/derivatives.json`: khoảng 12 concept (`id`, `name`, `prerequisites`, `keywords`, mẫu bài, đáp án sai điển hình). Mỗi bài chẩn đoán đo **một** kỹ năng. Kiểm tra không có chu trình khi nạp.

**BKT**, giá trị khởi đầu trong file cấu hình (chưa hiệu chỉnh): prior 0.3, learn 0.15, guess 0.2, slip 0.1, ngưỡng thành thạo 0.95.
- `Unverified` không cập nhật.
- Đúng sau khi đã nhận gợi ý: chỉ áp bước learn, không tính là bằng chứng làm đúng độc lập.
- Lưu mỗi lần cập nhật: attempt, mức gợi ý, phiên bản tham số.

**Chẩn đoán:** ưu tiên concept từ giả thuyết lỗi, sau đó prerequisite trực tiếp có mastery thấp nhất. Một concept bị coi là hổng khi sai 2 câu thăm dò. Đi xuống đến khi gặp concept hổng mà các prerequisite đều đạt. Tối đa 6 câu; hết câu mà chưa rõ thì trả `Inconclusive`.

## 7. Phiên học (state machine)
```
Present -> Checking
Checking -> Unverified -> Present (viết lại cùng bài)
Checking -> Correct -> cập nhật mastery -> Present (bài mới)
Checking -> Incorrect lần 1, 2 -> Hint -> Present (cùng bài)
Checking -> Incorrect lần 3 -> Diagnose -> Reteach -> Present
```
Gợi ý tăng dần: câu hỏi gợi mở, rồi nhắc quy tắc. Khi Reteach mới đưa ví dụ tương tự và giải thích chi tiết.

Chọn bài: concept chưa thành thạo mà prerequisite đã đạt, mastery thấp trước.

LLM trả JSON theo schema, có timeout và tối đa 1 lần thử lại. LLM lỗi thì dùng gợi ý soạn sẵn trong content. Chỉ phần hỏi đáp tự do dùng tool calling (`search_documents`, `get_mastery`), tối đa 4 lượt gọi.

## 8. RAG tài liệu học tập
- **Nạp:** PDF có chữ, Markdown, TXT. Chia đoạn theo trang, có gối nhau; giữ tên, trang, tiêu đề. Trùng hash thì bỏ qua.
- **Tìm:** FTS5 + cosine (quét toàn bộ), gộp bằng Reciprocal Rank Fusion, lấy 5 đoạn.
- **Dùng khi Reteach:** truy vấn bằng tên và `keywords` của concept bị hổng.
- **Dùng khi hỏi đáp:** trả lời kèm nguồn, bấm xem đoạn gốc. Markdown và TXT trích theo tiêu đề thay cho số trang.
- Trích dẫn lấy từ metadata, không để LLM tự viết. Không đủ bằng chứng thì nói rõ. Chữ trong tài liệu là dữ liệu, không phải lệnh.

## 9. Đọc ảnh (chữ in)
Model đọc ảnh, trả JSON biểu thức. Người học **sửa và xác nhận** rồi mới chấm.

## 10. MCP
Tool: `get_next_exercise`, `check_answer`, `get_mastery`, `search_documents`.
`server.py` không chứa logic. Gọi `tutor-cli` bằng danh sách tham số (không qua shell), JSON qua stdin/stdout, có timeout và lỗi có cấu trúc. Ghim phiên bản `fastmcp`. Test bằng client của FastMCP.

## 11. Dữ liệu
```
attempts(id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at)
mastery(concept_id, probability, updated_at)
mastery_events(id, attempt_id, concept_id, prior, posterior, param_version)
sessions(id, state, concept_id, wrong_count, probe_count, updated_at)
documents(id, name, hash)
chunks(id, document_id, page, heading, text, embedding)
```
Cập nhật attempt và mastery trong cùng một transaction.

## 12. Giao diện
Luyện tập · Bản đồ kiến thức (màu theo mastery) · Tài liệu (nạp, hỏi đáp) · Cài đặt (model, tình trạng Ollama). Câu trả lời tự do hiển thị streaming, có nút hủy. Báo rõ khi thiếu Ollama hoặc model.

## 13. Module
Xong module nào (đạt tiêu chí) thì làm tiếp module sau, không theo lịch.

| Module | Việc | Cần trước | Xong khi |
|---|---|---|---|
| M1 Nền | Khung project, DB, `LlmClient`, gọi Ollama | không | App mở được; ghi token/giây, thời gian chờ chữ đầu, RAM đỉnh |
| M2 Bộ chấm | Chuẩn hóa đầu vào, kiểm tra số, kiểm tra phép tách | M1 | Test đúng, sai, dạng tương đương, sai cú pháp, ngoài miền đều qua |
| M3 Luyện tập | Content bài tập, giao diện, nhập có hướng dẫn | M2 | Trọn vòng hỏi, chấm, lưu |
| M4 Người học | Đồ thị, BKT, phân loại lỗi, chẩn đoán | M3 | 20 tình huống chạy được và có log bằng chứng |
| M5 Gia sư | State machine, gợi ý | M4 | Chạy được cả khi tắt LLM |
| M6 RAG | Nạp, tìm, trích dẫn, nối vào Reteach | M5 | Trích đúng nguồn |
| M7 Đọc ảnh | Chữ in, sửa và xác nhận | M3 | Tải, sửa, xác nhận, chấm |
| M8 MCP | `tutor-cli`, FastMCP | M6 | Client MCP gọi được 4 tool |
| M9 Hoàn thiện | Đo, đóng gói, demo | các module trên | Bộ cài và bảng số đo thật |

Muốn cắt bớt thì cắt M7 trước.

## 14. Đo lường
Viết test và thu dữ liệu từ sớm, tách tập phát triển và tập đánh giá, cố định seed, model, cấu hình.

| Đo | Dữ liệu | So với |
|---|---|---|
| Chấm bài: độ chính xác, tỉ lệ chấp nhận nhầm, tỉ lệ `Unverified` | 100 đáp án gắn nhãn | chỉ dùng LLM |
| Tìm đúng lỗ hổng, số câu cần hỏi | 20 tình huống soạn tay | chỉ truy ngược prerequisite, không phân loại lỗi |
| RAG: recall@5, đúng trang | 30 câu | từ khóa, vector, kết hợp |

Ghi thêm tốc độ và RAM trên máy đích. Tình huống giả lập chỉ kiểm tra thuật toán, **không chứng minh người học tiến bộ**. Chỉ công bố số đã đo thật.

## 15. Quy tắc cho AI agent
- Làm từng module ở mục 13, xong thì báo cáo và dừng.
- `cargo fmt`, `cargo clippy`, `cargo test`, build frontend đều qua mới báo xong.
- Test không phụ thuộc Ollama thật.
- Không bịa kết quả; chưa chạy được thì nói rõ.
- Không gửi dữ liệu người dùng ra ngoài.
- Commit nhỏ. Giải thích ngắn quyết định quan trọng để người làm hiểu và trả lời phỏng vấn được.
- Spec có chỗ mâu thuẫn hoặc không khả thi thì hỏi, không tự đổi phạm vi.
