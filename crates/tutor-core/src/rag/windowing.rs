//! Pure section windowing for study-material ingestion.
//!
//! One section has one source location. Windows are measured in Unicode
//! scalar values, repeat the configured overlap at the next start, and stop at
//! the first window reaching the section end. Whitespace-only windows are
//! skipped; every emitted chunk preserves the exact original slice.

use thiserror::Error;

/// Initial chunk size in Unicode scalar values (an engineering setting, not a
/// measured optimum).
pub const DEFAULT_CHUNK_WINDOW: usize = 800;
/// Initial overlap in Unicode scalar values between consecutive windows.
pub const DEFAULT_CHUNK_OVERLAP: usize = 120;

/// Where a section came from in its source document.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SourceLocation {
    /// One-based physical page number from a PDF.
    Page(u32),
    /// Section heading text, or the document stem for unheaded text.
    Heading(String),
}

/// One ordered, nonblank chunk draft ready for embedding and storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDraft {
    /// Source location inherited from the section.
    pub location: SourceLocation,
    /// Exact original text slice for this window.
    pub text: String,
}

/// Typed failure from section windowing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WindowError {
    /// Window must be greater than zero and overlap must be less than window.
    #[error(
        "invalid section window: window must be greater than zero and overlap must be less than window"
    )]
    InvalidWindow,
}

/// Splits one source section into ordered nonblank chunk drafts.
///
/// Takes up to `window` Unicode scalar values per window, repeated
/// `overlap` scalar values at the next start, and stops at the first window
/// reaching the end of `text`. Windows consisting only of Unicode whitespace
/// are skipped. Nonblank windows keep the exact original slice. The function
/// never mixes text or locations across sections.
pub fn split_section(
    location: &SourceLocation,
    text: &str,
    window: usize,
    overlap: usize,
) -> Result<Vec<ChunkDraft>, WindowError> {
    if window == 0 || overlap >= window {
        return Err(WindowError::InvalidWindow);
    }

    let mut boundaries: Vec<usize> = text.char_indices().map(|(index, _)| index).collect();
    boundaries.push(text.len());
    let scalar_count = boundaries.len().saturating_sub(1);

    let mut chunks = Vec::new();
    let mut start = 0usize;
    loop {
        let end = start.saturating_add(window).min(scalar_count);
        let slice = &text[boundaries[start]..boundaries[end]];
        if !slice.trim().is_empty() {
            chunks.push(ChunkDraft {
                location: location.clone(),
                text: slice.to_owned(),
            });
        }
        if end == scalar_count {
            break;
        }
        start += window - overlap;
    }
    Ok(chunks)
}
