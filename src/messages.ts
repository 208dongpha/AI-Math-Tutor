import type { Language } from "./i18n";
import type { ApiError } from "./types";

const ERROR_GUIDANCE_EN: Record<string, string> = {
  INVALID_CONFIG:
    "The local configuration is invalid. Check TUTOR_DB_PATH and restart the app.",
  INVALID_INPUT:
    "The request to the core is invalid. Select the model again and retry.",
  DB_OPEN_FAILED:
    "The local database could not be opened. Check write permission for the data directory and retry.",
  DB_CORRUPT:
    "The database file is corrupt. The app does not delete or replace it; back it up and handle it manually.",
  DB_BUSY:
    "The database is busy. Close another process using the same file and retry.",
  DB_SCHEMA_UNSUPPORTED:
    "The database was created by a newer version. Use the matching app version or back up the file before acting.",
  OLLAMA_UNAVAILABLE:
    "Ollama is not reachable at 127.0.0.1:11434. Start Ollama, then select Check again.",
  MODEL_MISSING:
    "The selected model is not installed. The machine owner must pull it, then check again.",
  LLM_TIMEOUT:
    "Ollama exceeded the response deadline. Retry when the machine is less busy.",
  LLM_PROTOCOL_ERROR:
    "Ollama returned an unexpected response. Check the Ollama version and retry.",
  LLM_REQUEST_FAILED:
    "The request to Ollama failed. Confirm Ollama is running and retry.",
  EXERCISE_NOT_FOUND:
    "That exercise is no longer in the local catalog. Select Next exercise and try again.",
  INVALID_PRACTICE_REQUEST:
    "The practice request was incomplete. Preview the current draft and try again.",
  INVALID_PRACTICE_EXPRESSION:
    "One expression could not be read. Check the highlighted field and preview again.",
  CONTENT_CATALOG_INVALID:
    "The local exercise catalog could not be loaded. Check the app installation and try again.",
  PRACTICE_SERIALIZATION_FAILED:
    "The attempt could not be prepared for saving. Retry checking the answer.",
  INVALID_TUTOR_REQUEST:
    "The tutor request was incomplete. Preview the current draft and try again.",
  INVALID_TUTOR_EXPRESSION:
    "One expression could not be read. Check the highlighted field and preview again.",
  TUTOR_ITEM_NOT_FOUND:
    "That tutor item is no longer in the local catalog. Reload the session and try again.",
  TUTOR_CONTENT_INVALID:
    "The local tutor content could not be loaded. Check the app installation and try again.",
  TUTOR_CONTENT_MISSING:
    "A required tutor skill has no available items. Check the local content.",
  TUTOR_MASTERY_INVALID:
    "Stored mastery data is invalid. Check the local data before continuing.",
  TUTOR_NO_ELIGIBLE_CONCEPT:
    "No tutor skill is eligible to continue. Check the local data or restart the session.",
  TUTOR_SESSION_NOT_FOUND:
    "The saved tutor session could not be found. Reload the session or restart it.",
  TUTOR_SESSION_INACTIVE:
    "This tutor session was replaced by a new session. Reload the latest session.",
  TUTOR_CONTENT_VERSION_MISMATCH:
    "The saved tutor session was created with different content. Restart the session to continue; prior attempts and mastery are kept.",
  TUTOR_STALE_REVISION:
    "This tutor session changed elsewhere. Reload the latest saved session before checking again.",
  TUTOR_INVALID_PHASE:
    "This tutor step cannot accept that action. Reload the latest session and continue from the current step.",
  TUTOR_SESSION_CORRUPT:
    "The saved tutor session cannot be resumed safely. Restart the session to continue; prior attempts and mastery are kept.",
  TUTOR_SESSION_SERIALIZATION_FAILED:
    "The tutor state could not be prepared for saving. Reload the session and try again.",
  MASTERY_UPDATE_FAILED:
    "Mastery could not be updated. Retry the check; your draft is preserved.",
  CORE_UNAVAILABLE:
    "The core is not ready. Retry after the desktop app finishes starting.",
  FRONTEND_ERROR:
    "The core is not ready. Retry after the desktop app finishes starting.",
};

const ERROR_GUIDANCE_VI: Record<string, string> = {
  INVALID_CONFIG:
    "Cấu hình cục bộ không hợp lệ. Kiểm tra TUTOR_DB_PATH và khởi động lại ứng dụng.",
  INVALID_INPUT:
    "Yêu cầu tới lõi không hợp lệ. Hãy chọn lại mô hình và thử lại.",
  DB_OPEN_FAILED:
    "Không thể mở cơ sở dữ liệu cục bộ. Kiểm tra quyền ghi thư mục dữ liệu và thử lại.",
  DB_CORRUPT:
    "Tệp cơ sở dữ liệu bị hỏng. Ứng dụng không xóa hay thay thế tệp; hãy sao lưu và xử lý thủ công.",
  DB_BUSY:
    "Cơ sở dữ liệu đang bận. Hãy đóng tiến trình khác đang dùng cùng tệp rồi thử lại.",
  DB_SCHEMA_UNSUPPORTED:
    "Cơ sở dữ liệu được tạo bởi phiên bản mới hơn. Hãy dùng đúng phiên bản ứng dụng hoặc sao lưu tệp trước khi thao tác.",
  OLLAMA_UNAVAILABLE:
    "Không thể kết nối Ollama tại 127.0.0.1:11434. Hãy khởi động Ollama rồi chọn Kiểm tra lại.",
  MODEL_MISSING:
    "Mô hình đã chọn chưa được cài đặt. Chủ máy cần tải mô hình rồi kiểm tra lại.",
  LLM_TIMEOUT:
    "Ollama vượt quá thời gian phản hồi. Hãy thử lại khi máy rảnh hơn.",
  LLM_PROTOCOL_ERROR:
    "Ollama trả về phản hồi không mong đợi. Kiểm tra phiên bản Ollama và thử lại.",
  LLM_REQUEST_FAILED:
    "Yêu cầu tới Ollama thất bại. Xác nhận Ollama đang chạy và thử lại.",
  EXERCISE_NOT_FOUND:
    "Bài tập không còn trong danh mục cục bộ. Hãy chọn Bài tiếp theo và thử lại.",
  INVALID_PRACTICE_REQUEST:
    "Yêu cầu luyện tập chưa đầy đủ. Hãy xem trước bản nháp hiện tại và thử lại.",
  INVALID_PRACTICE_EXPRESSION:
    "Không đọc được một biểu thức. Kiểm tra ô được đánh dấu và xem trước lại.",
  CONTENT_CATALOG_INVALID:
    "Không thể tải danh mục bài tập cục bộ. Kiểm tra bản cài đặt ứng dụng và thử lại.",
  PRACTICE_SERIALIZATION_FAILED:
    "Không thể chuẩn bị lượt làm để lưu. Hãy thử kiểm tra đáp án lại.",
  INVALID_TUTOR_REQUEST:
    "Yêu cầu Gia sư chưa đầy đủ. Hãy xem trước bản nháp hiện tại và thử lại.",
  INVALID_TUTOR_EXPRESSION:
    "Không đọc được một biểu thức. Kiểm tra ô được đánh dấu và xem trước lại.",
  TUTOR_ITEM_NOT_FOUND:
    "Bài Gia sư không còn trong danh mục cục bộ. Hãy tải lại phiên và thử lại.",
  TUTOR_CONTENT_INVALID:
    "Không thể tải nội dung Gia sư cục bộ. Kiểm tra bản cài đặt ứng dụng và thử lại.",
  TUTOR_CONTENT_MISSING:
    "Một kỹ năng Gia sư bắt buộc chưa có bài. Kiểm tra nội dung cục bộ.",
  TUTOR_MASTERY_INVALID:
    "Dữ liệu thành thạo đã lưu không hợp lệ. Kiểm tra dữ liệu cục bộ trước khi tiếp tục.",
  TUTOR_NO_ELIGIBLE_CONCEPT:
    "Không có kỹ năng Gia sư nào đủ điều kiện tiếp tục. Kiểm tra dữ liệu cục bộ hoặc khởi động lại phiên.",
  TUTOR_SESSION_NOT_FOUND:
    "Không tìm thấy phiên Gia sư đã lưu. Hãy tải lại hoặc khởi động lại phiên.",
  TUTOR_SESSION_INACTIVE:
    "Phiên Gia sư này đã được thay bằng phiên mới. Hãy tải lại phiên mới nhất.",
  TUTOR_CONTENT_VERSION_MISMATCH:
    "Phiên Gia sư đã lưu được tạo với nội dung khác. Hãy khởi động lại phiên để tiếp tục; các lượt làm và mức thành thạo trước đó được giữ nguyên.",
  TUTOR_STALE_REVISION:
    "Phiên Gia sư đã thay đổi ở nơi khác. Hãy tải lại phiên đã lưu mới nhất trước khi kiểm tra lại.",
  TUTOR_INVALID_PHASE:
    "Bước Gia sư này không nhận thao tác đó. Hãy tải lại phiên mới nhất và tiếp tục từ bước hiện tại.",
  TUTOR_SESSION_CORRUPT:
    "Không thể tiếp tục phiên Gia sư đã lưu một cách an toàn. Hãy khởi động lại phiên để tiếp tục; các lượt làm và mức thành thạo trước đó được giữ nguyên.",
  TUTOR_SESSION_SERIALIZATION_FAILED:
    "Không thể chuẩn bị trạng thái Gia sư để lưu. Hãy tải lại phiên và thử lại.",
  MASTERY_UPDATE_FAILED:
    "Không thể cập nhật mức thành thạo. Hãy thử lại; bản nháp của bạn được giữ nguyên.",
  CORE_UNAVAILABLE:
    "Lõi chưa sẵn sàng. Hãy thử lại sau khi ứng dụng máy tính khởi động xong.",
  FRONTEND_ERROR:
    "Lõi chưa sẵn sàng. Hãy thử lại sau khi ứng dụng máy tính khởi động xong.",
};

const FALLBACK_GUIDANCE_EN =
  "The core returned no valid response. Check again later.";
const FALLBACK_GUIDANCE_VI =
  "Lõi không trả về phản hồi hợp lệ. Hãy kiểm tra lại sau.";

export function describeError(
  error: ApiError,
  language: Language = "en",
): string {
  if (language === "vi") {
    return ERROR_GUIDANCE_VI[error.code] ?? FALLBACK_GUIDANCE_VI;
  }
  return ERROR_GUIDANCE_EN[error.code] ?? FALLBACK_GUIDANCE_EN;
}

const numberFormat = new Intl.NumberFormat("en-US", {
  maximumFractionDigits: 2,
});

export function formatNumber(value: number): string {
  return numberFormat.format(value);
}

export function formatRate(
  value: number | null,
  language: Language = "en",
): string {
  if (value === null) {
    return language === "vi" ? "Không khả dụng" : "Unavailable";
  }
  return language === "vi"
    ? `${formatNumber(value)} token/giây`
    : `${formatNumber(value)} tokens/second`;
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
