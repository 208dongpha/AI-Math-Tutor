import type { ApiError } from "./types";

const ERROR_GUIDANCE: Record<string, string> = {
  INVALID_CONFIG:
    "Cấu hình cục bộ không hợp lệ. Kiểm tra biến TUTOR_DB_PATH rồi khởi động lại ứng dụng.",
  INVALID_INPUT:
    "Dữ liệu gửi tới lớp lõi không hợp lệ. Hãy chọn lại model và thử lại.",
  DB_OPEN_FAILED:
    "Không mở được cơ sở dữ liệu cục bộ. Kiểm tra quyền ghi thư mục dữ liệu rồi thử lại.",
  DB_CORRUPT:
    "Tệp cơ sở dữ liệu bị hỏng. Ứng dụng không tự xóa hay thay thế tệp; hãy sao lưu và xử lý thủ công.",
  DB_BUSY:
    "Cơ sở dữ liệu đang bận. Đóng tiến trình khác đang dùng cùng tệp rồi thử lại.",
  DB_SCHEMA_UNSUPPORTED:
    "Cơ sở dữ liệu được tạo bởi phiên bản mới hơn. Hãy dùng đúng phiên bản ứng dụng hoặc sao lưu tệp trước khi xử lý.",
  OLLAMA_UNAVAILABLE:
    "Chưa kết nối được Ollama tại 127.0.0.1:11434. Hãy mở Ollama rồi bấm Kiểm tra lại.",
  MODEL_MISSING:
    "Model đã chọn chưa được cài. Chủ máy cần tự chạy lệnh tải model rồi kiểm tra lại.",
  LLM_TIMEOUT:
    "Ollama phản hồi quá thời gian cho phép. Hãy thử lại khi máy bớt tải.",
  LLM_PROTOCOL_ERROR:
    "Phản hồi từ Ollama không đúng định dạng mong đợi. Kiểm tra phiên bản Ollama rồi thử lại.",
  LLM_REQUEST_FAILED:
    "Yêu cầu tới Ollama thất bại. Kiểm tra Ollama đang chạy rồi thử lại.",
  CORE_UNAVAILABLE:
    "Lớp lõi chưa sẵn sàng. Hãy thử lại sau khi ứng dụng desktop hoàn tất khởi động.",
  FRONTEND_ERROR:
    "Lớp lõi chưa sẵn sàng. Hãy thử lại sau khi ứng dụng desktop hoàn tất khởi động.",
};

const FALLBACK_GUIDANCE =
  "Không nhận được phản hồi hợp lệ từ lớp lõi. Hãy kiểm tra lại sau.";

export function describeError(error: ApiError): string {
  return ERROR_GUIDANCE[error.code] ?? FALLBACK_GUIDANCE;
}

const numberFormat = new Intl.NumberFormat("vi-VN", {
  maximumFractionDigits: 2,
});

export function formatNumber(value: number): string {
  return numberFormat.format(value);
}

export function formatRate(value: number | null): string {
  return value === null ? "Không có" : `${formatNumber(value)} token/giây`;
}

export function formatDurationMs(value: number): string {
  return `${formatNumber(value)} ms`;
}

export function formatFirstText(value: number): string {
  return formatDurationMs(value);
}

export function formatDigest(value: string): string {
  return value.length > 16 ? `${value.slice(0, 16)}…` : value;
}
