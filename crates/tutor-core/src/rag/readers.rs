//! Study-material file readers and source-location extraction.
//!
//! Readers take a bounded snapshot of one selected regular file, detect the
//! supported format from its extension, and produce ordered source sections
//! with one-based physical PDF pages or stable headings. File paths and raw
//! document contents are never included in errors or debug output.

use std::cell::Cell;
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::rc::Rc;

use thiserror::Error;

use crate::rag::windowing::{ChunkDraft, SectionWindows, SourceLocation, WindowError};

/// Maximum selected file snapshot size: 20 MiB.
pub const MAX_DOCUMENT_BYTES: usize = 20 * 1024 * 1024;
/// Maximum extracted Unicode scalar values across all sections.
pub const MAX_EXTRACTED_SCALARS: usize = 2_000_000;
/// Maximum chunks produced for one document.
pub const MAX_CHUNKS: usize = 5_000;

/// Supported local study-material formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFormat {
    /// Text PDF read with `pdf-extract`.
    Pdf,
    /// UTF-8 Markdown split at ATX headings outside fenced code.
    Markdown,
    /// UTF-8 plain text kept as one section unless explicit ATX headings exist.
    Txt,
}

impl DocumentFormat {
    /// Detects a supported format from the file extension (case-insensitive).
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "pdf" => Some(Self::Pdf),
            "md" | "markdown" => Some(Self::Markdown),
            "txt" => Some(Self::Txt),
            _ => None,
        }
    }
}

/// Bounded snapshot of one selected local file.
///
/// `bytes` are the exact original file bytes so ingestion can compute the
/// SHA-256 duplicate key. Neither an absolute path nor raw content is shown in
/// `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct FileSnapshot {
    /// Original file name only, without any directory components.
    pub display_name: String,
    /// Detected document format.
    pub format: DocumentFormat,
    /// Exact original file bytes.
    pub bytes: Vec<u8>,
}

impl fmt::Debug for FileSnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FileSnapshot")
            .field("display_name", &self.display_name)
            .field("format", &self.format)
            .field("bytes_len", &self.bytes.len())
            .finish()
    }
}

/// One extracted source section with exactly one location.
///
/// `Debug` redacts both heading text and excerpt content; only location kind and
/// text length are shown.
#[derive(Clone, PartialEq, Eq)]
pub struct SourceSection {
    /// Page number or heading for this section.
    pub location: SourceLocation,
    /// Extracted section text with surrounding blank lines removed.
    pub text: String,
}

impl fmt::Debug for SourceSection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SourceSection")
            .field("location", &self.location)
            .field("text_len", &self.text.chars().count())
            .finish()
    }
}

/// Typed failures from reading and preparing study-material files.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReadError {
    /// File extension is not PDF, Markdown or TXT.
    #[error("unsupported document format")]
    UnsupportedFormat,
    /// File is missing, not a regular file or could not be read.
    #[error("document file could not be read")]
    UnreadableFile,
    /// Original file exceeds the 20 MiB snapshot limit.
    #[error("document exceeds the file size limit")]
    FileTooLarge,
    /// Extracted text exceeds the Unicode scalar-value limit.
    #[error("document exceeds the extracted text limit")]
    TooManyScalars,
    /// Windowed sections exceed the chunk-count limit.
    #[error("document exceeds the chunk limit")]
    TooManyChunks,
    /// Markdown/TXT bytes are not valid UTF-8.
    #[error("document is not valid UTF-8")]
    InvalidEncoding,
    /// PDF could not be parsed or extracted safely.
    #[error("document is not a readable text PDF")]
    UnreadablePdf,
    /// PDF is encrypted and must be rejected without a password flow.
    #[error("encrypted PDF documents are not supported")]
    EncryptedPdf,
    /// Document produced no nonblank extractable text.
    #[error("document contains no extractable text")]
    NoText,
    /// Section windowing parameters are invalid.
    #[error("invalid section window")]
    InvalidWindow(#[from] WindowError),
}

impl ReadError {
    /// Stable API code for this failure without leaking local paths/content.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedFormat => "RAG_UNSUPPORTED_FORMAT",
            Self::UnreadableFile => "RAG_FILE_READ_FAILED",
            Self::FileTooLarge => "RAG_FILE_TOO_LARGE",
            Self::TooManyScalars => "RAG_TEXT_TOO_LARGE",
            Self::TooManyChunks => "RAG_CHUNK_LIMIT",
            Self::InvalidEncoding => "RAG_INVALID_ENCODING",
            Self::UnreadablePdf => "RAG_PDF_UNREADABLE",
            Self::EncryptedPdf => "RAG_PDF_ENCRYPTED",
            Self::NoText => "RAG_NO_TEXT",
            Self::InvalidWindow(_) => "RAG_INVALID_WINDOW",
        }
    }
}

/// Reads a bounded snapshot of one selected regular file.
///
/// Detects the format from the extension, rejects non-regular files and files
/// above [`MAX_DOCUMENT_BYTES`], keeps only the original file name as
/// `display_name`, and reads at most one byte over the limit to detect growth.
pub fn read_file_snapshot(path: &Path) -> Result<FileSnapshot, ReadError> {
    let format = DocumentFormat::from_path(path).ok_or(ReadError::UnsupportedFormat)?;
    let display_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or(ReadError::UnreadableFile)?
        .to_string();
    let metadata = std::fs::metadata(path).map_err(|_| ReadError::UnreadableFile)?;
    if !metadata.is_file() {
        return Err(ReadError::UnreadableFile);
    }
    if metadata.len() > MAX_DOCUMENT_BYTES as u64 {
        return Err(ReadError::FileTooLarge);
    }
    let file = File::open(path).map_err(|_| ReadError::UnreadableFile)?;
    let opened_metadata = file.metadata().map_err(|_| ReadError::UnreadableFile)?;
    if !opened_metadata.is_file() {
        return Err(ReadError::UnreadableFile);
    }
    if opened_metadata.len() > MAX_DOCUMENT_BYTES as u64 {
        return Err(ReadError::FileTooLarge);
    }
    let limit = (MAX_DOCUMENT_BYTES as u64).saturating_add(1);
    let mut bytes = Vec::new();
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|_| ReadError::UnreadableFile)?;
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(ReadError::FileTooLarge);
    }
    Ok(FileSnapshot {
        display_name,
        format,
        bytes,
    })
}

/// Reads and extracts source sections directly from a selected file.
pub fn read_sections(path: &Path) -> Result<Vec<SourceSection>, ReadError> {
    let snapshot = read_file_snapshot(path)?;
    extract_sections(&snapshot)
}

/// Extracts ordered source sections from a bounded file snapshot.
///
/// PDFs preserve one-based physical page numbers, including gaps caused by
/// empty pages. Markdown is split at ATX headings outside fenced code. TXT
/// stays one section headed by the file stem unless it contains explicit ATX
/// headings. Whitespace-only sections are omitted; documents with no
/// extractable text return [`ReadError::NoText`].
pub fn extract_sections(snapshot: &FileSnapshot) -> Result<Vec<SourceSection>, ReadError> {
    let sections = match snapshot.format {
        DocumentFormat::Pdf => extract_pdf_sections(&snapshot.bytes)?,
        DocumentFormat::Markdown | DocumentFormat::Txt => {
            let text = decode_utf8(&snapshot.bytes)?;
            if text.chars().count() > MAX_EXTRACTED_SCALARS {
                return Err(ReadError::TooManyScalars);
            }
            let stem = file_stem(&snapshot.display_name);
            let sections = if snapshot.format == DocumentFormat::Markdown {
                split_headings(text, &stem, true)
            } else {
                split_headings(text, &stem, false)
            };
            if sections.is_empty() {
                return Err(ReadError::NoText);
            }
            sections
        }
    };
    Ok(sections)
}

/// Applies T1 section windowing to extracted sections while enforcing global
/// document text and chunk limits.
pub fn window_sections(
    sections: &[SourceSection],
    window: usize,
    overlap: usize,
) -> Result<Vec<ChunkDraft>, ReadError> {
    window_sections_with_limit(sections, window, overlap, MAX_CHUNKS)
}

fn window_sections_with_limit(
    sections: &[SourceSection],
    window: usize,
    overlap: usize,
    max_chunks: usize,
) -> Result<Vec<ChunkDraft>, ReadError> {
    let scalar_total = sections.iter().fold(0usize, |total, section| {
        total.saturating_add(section.text.chars().count())
    });
    if scalar_total > MAX_EXTRACTED_SCALARS {
        return Err(ReadError::TooManyScalars);
    }
    let mut chunks = Vec::new();
    for section in sections {
        append_section_windows(
            &mut chunks,
            &section.location,
            &section.text,
            window,
            overlap,
            max_chunks,
        )?;
    }
    Ok(chunks)
}

fn append_section_windows(
    chunks: &mut Vec<ChunkDraft>,
    location: &SourceLocation,
    text: &str,
    window: usize,
    overlap: usize,
    max_chunks: usize,
) -> Result<(), ReadError> {
    for slice in SectionWindows::new(text, window, overlap)? {
        if chunks.len() >= max_chunks {
            return Err(ReadError::TooManyChunks);
        }
        chunks.push(ChunkDraft {
            location: location.clone(),
            text: slice.to_owned(),
        });
    }
    Ok(())
}

fn decode_utf8(bytes: &[u8]) -> Result<&str, ReadError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ReadError::InvalidEncoding)?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn file_stem(display_name: &str) -> String {
    let stem = Path::new(display_name)
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or(display_name);
    stem.to_string()
}

fn extract_pdf_sections(bytes: &[u8]) -> Result<Vec<SourceSection>, ReadError> {
    extract_pdf_sections_with_limit(bytes, MAX_EXTRACTED_SCALARS)
}

fn extract_pdf_sections_with_limit(
    bytes: &[u8],
    max_scalars: usize,
) -> Result<Vec<SourceSection>, ReadError> {
    match catch_unwind(AssertUnwindSafe(|| {
        extract_pdf_sections_inner(bytes, max_scalars)
    })) {
        Ok(result) => result,
        Err(_) => Err(ReadError::UnreadablePdf),
    }
}

fn extract_pdf_sections_inner(
    bytes: &[u8],
    max_scalars: usize,
) -> Result<Vec<SourceSection>, ReadError> {
    let document = pdf_extract::Document::load_mem(bytes).map_err(|_| ReadError::UnreadablePdf)?;
    if document.is_encrypted() {
        return Err(ReadError::EncryptedPdf);
    }
    let pages = document.get_pages();
    if pages.is_empty() {
        return Err(ReadError::NoText);
    }
    let mut sections = Vec::new();
    let mut scalar_total = 0usize;
    for (page_number, _) in pages {
        let remaining = max_scalars.saturating_sub(scalar_total);
        let exceeded = Rc::new(Cell::new(false));
        let mut text = String::new();
        let result = {
            let sink = BoundedTextSink {
                output: &mut text,
                remaining,
                exceeded: Rc::clone(&exceeded),
            };
            let mut output = pdf_extract::PlainTextOutput::new(sink);
            pdf_extract::output_doc_page(&document, &mut output, page_number)
        };
        if exceeded.get() {
            return Err(ReadError::TooManyScalars);
        }
        result.map_err(|_| ReadError::UnreadablePdf)?;
        scalar_total = scalar_total.saturating_add(text.chars().count());
        let lines: Vec<&str> = text.lines().collect();
        if let Some(body) = trim_blank_lines(&lines) {
            sections.push(SourceSection {
                location: SourceLocation::Page(page_number),
                text: body,
            });
        }
    }
    if sections.is_empty() {
        return Err(ReadError::NoText);
    }
    Ok(sections)
}

/// Bounded text sink that refuses any write that would exceed the remaining
/// Unicode scalar budget instead of allowing pdf-extract to grow an unbounded
/// page buffer.
struct BoundedTextSink<'a> {
    output: &'a mut String,
    remaining: usize,
    exceeded: Rc<Cell<bool>>,
}

impl fmt::Write for BoundedTextSink<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let scalars = value.chars().count();
        if scalars > self.remaining {
            self.exceeded.set(true);
            return Err(fmt::Error);
        }
        self.remaining -= scalars;
        self.output.push_str(value);
        Ok(())
    }
}

impl<'a> pdf_extract::ConvertToFmt for BoundedTextSink<'a> {
    type Writer = BoundedTextSink<'a>;

    fn convert(self) -> Self::Writer {
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fence {
    marker: char,
    length: usize,
}

fn split_headings(text: &str, stem: &str, respect_fences: bool) -> Vec<SourceSection> {
    let mut sections = Vec::new();
    let mut current_heading: Option<String> = None;
    let mut body_lines: Vec<&str> = Vec::new();
    let mut fence: Option<Fence> = None;

    for line in text.lines() {
        if respect_fences {
            if let Some(open) = fence {
                if is_closing_fence(line, open) {
                    fence = None;
                }
                body_lines.push(line);
                continue;
            }
            if let Some(open) = opening_fence(line) {
                fence = Some(open);
                body_lines.push(line);
                continue;
            }
        }
        if let Some(heading) = atx_heading(line) {
            flush_section(&mut sections, current_heading.as_deref(), &body_lines, stem);
            body_lines.clear();
            current_heading = Some(if heading.is_empty() {
                stem.to_string()
            } else {
                heading
            });
        } else {
            body_lines.push(line);
        }
    }
    flush_section(&mut sections, current_heading.as_deref(), &body_lines, stem);
    sections
}

fn flush_section(
    sections: &mut Vec<SourceSection>,
    heading: Option<&str>,
    body_lines: &[&str],
    stem: &str,
) {
    let Some(body) = trim_blank_lines(body_lines) else {
        return;
    };
    let location = SourceLocation::heading(
        heading
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(stem),
    );
    sections.push(SourceSection {
        location,
        text: body,
    });
}

/// Removes only surrounding blank lines. Nonblank line indentation, tabs and
/// trailing spaces (such as Markdown hard breaks) are preserved exactly.
fn trim_blank_lines(lines: &[&str]) -> Option<String> {
    let start = lines.iter().position(|line| !line.trim().is_empty())?;
    let end = lines.iter().rposition(|line| !line.trim().is_empty())?;
    Some(lines[start..=end].join("\n"))
}

fn opening_fence(line: &str) -> Option<Fence> {
    let trimmed = strip_up_to_three_spaces(line)?;
    let marker = trimmed.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let length = trimmed.chars().take_while(|&ch| ch == marker).count();
    if length < 3 {
        return None;
    }
    let rest = trimmed.get(length..)?;
    if marker == '`' && rest.contains('`') {
        return None;
    }
    Some(Fence { marker, length })
}

fn is_closing_fence(line: &str, open: Fence) -> bool {
    let Some(trimmed) = strip_up_to_three_spaces(line) else {
        return false;
    };
    let count = trimmed.chars().take_while(|&ch| ch == open.marker).count();
    if count < open.length {
        return false;
    }
    trimmed
        .get(count..)
        .map(|rest| rest.trim().is_empty())
        .unwrap_or(false)
}

fn strip_up_to_three_spaces(line: &str) -> Option<&str> {
    let spaces = line.chars().take_while(|&ch| ch == ' ').count();
    if spaces > 3 {
        return None;
    }
    line.get(spaces..)
}

fn atx_heading(line: &str) -> Option<String> {
    let trimmed = strip_up_to_three_spaces(line)?;
    let hashes = trimmed.chars().take_while(|&ch| ch == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = trimmed.get(hashes..)?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let content = rest.trim();
    let without_closing = content.trim_end_matches('#');
    let content = if without_closing.is_empty() {
        ""
    } else if without_closing.len() < content.len() && without_closing.ends_with([' ', '\t']) {
        without_closing.trim_end()
    } else {
        content
    };
    Some(content.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading_pointer(location: &SourceLocation) -> usize {
        match location {
            SourceLocation::Heading(text) => text.as_ptr() as usize,
            SourceLocation::Page(_) => panic!("expected heading"),
        }
    }

    #[test]
    fn append_section_windows_stops_before_excess_window_and_skips_blank_windows() {
        let heading = SourceLocation::heading("Shared heading sentinel for budget test");
        let mut chunks = vec![ChunkDraft {
            location: heading.clone(),
            text: "seed".to_string(),
        }];
        let error = append_section_windows(&mut chunks, &heading, "  ab  ", 1, 0, 2)
            .expect_err("excess second nonblank window");
        assert_eq!(error, ReadError::TooManyChunks);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[1].text, "a");
        assert_eq!(
            heading_pointer(&chunks[0].location),
            heading_pointer(&chunks[1].location)
        );
    }

    #[test]
    fn window_sections_with_limit_skips_whitespace_windows_without_spending_budget() {
        let sections = vec![
            SourceSection {
                location: SourceLocation::Page(1),
                text: "ab".to_string(),
            },
            SourceSection {
                location: SourceLocation::Page(2),
                text: "   \n\t".to_string(),
            },
        ];
        let chunks = window_sections_with_limit(&sections, 1, 0, 2).expect("budget fits");
        assert_eq!(
            chunks
                .iter()
                .map(|chunk| chunk.text.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );

        let excess = vec![
            SourceSection {
                location: SourceLocation::Page(1),
                text: "ab".to_string(),
            },
            SourceSection {
                location: SourceLocation::Page(2),
                text: "  c".to_string(),
            },
        ];
        assert_eq!(
            window_sections_with_limit(&excess, 1, 0, 2).expect_err("first excess window"),
            ReadError::TooManyChunks
        );
    }

    #[test]
    fn bounded_text_sink_stops_before_exceeding_scalar_budget() {
        use std::fmt::Write as _;

        let mut output = String::new();
        let exceeded = Rc::new(Cell::new(false));
        {
            let mut sink = BoundedTextSink {
                output: &mut output,
                remaining: 2,
                exceeded: Rc::clone(&exceeded),
            };
            assert!(sink.write_str("é").is_ok());
            assert!(sink.write_str("x").is_ok());
            assert!(!exceeded.get());
            assert!(sink.write_str("y").is_err());
            assert!(exceeded.get());
            assert!(sink.write_str("z").is_err());
        }
        assert_eq!(output, "éx");
    }

    #[test]
    fn pdf_extraction_enforces_cumulative_budget_and_keeps_ordinary_errors() {
        let page_gap = include_bytes!("../../tests/fixtures/rag/page_gap.pdf");
        let sections = extract_pdf_sections_with_limit(page_gap, 100).expect("within budget");
        assert_eq!(
            sections
                .iter()
                .map(|section| section.location.clone())
                .collect::<Vec<_>>(),
            vec![SourceLocation::Page(1), SourceLocation::Page(3)]
        );
        assert_eq!(sections[0].text, "Page one: derivative definition.");
        assert_eq!(sections[1].text, "Page three: power rule.");

        let over_limit = extract_pdf_sections_with_limit(page_gap, 40)
            .expect_err("cumulative page output over budget");
        assert_eq!(over_limit, ReadError::TooManyScalars);
        assert_eq!(over_limit.code(), "RAG_TEXT_TOO_LARGE");

        let first_page_over =
            extract_pdf_sections_with_limit(page_gap, 1).expect_err("first page over budget");
        assert_eq!(first_page_over, ReadError::TooManyScalars);

        let encrypted = include_bytes!("../../tests/fixtures/rag/encrypted.pdf");
        assert_eq!(
            extract_pdf_sections_with_limit(encrypted, 100).expect_err("encrypted"),
            ReadError::EncryptedPdf
        );
        let graphics = include_bytes!("../../tests/fixtures/rag/graphics_only.pdf");
        assert_eq!(
            extract_pdf_sections_with_limit(graphics, 100).expect_err("no text"),
            ReadError::NoText
        );
        assert_eq!(
            extract_pdf_sections_with_limit(b"%PDF-1.7\nbroken", 100).expect_err("malformed"),
            ReadError::UnreadablePdf
        );
    }
}
