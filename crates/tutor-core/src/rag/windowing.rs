//! Pure section windowing for study-material ingestion.
//!
//! One section has one source location. Windows are measured in Unicode
//! scalar values, repeat the configured overlap at the next start, and stop at
//! the first window reaching the section end. Whitespace-only windows are
//! skipped; every emitted chunk preserves the exact original slice.

use std::fmt;
use std::sync::Arc;

use thiserror::Error;

/// Initial chunk size in Unicode scalar values (an engineering setting, not a
/// measured optimum).
pub const DEFAULT_CHUNK_WINDOW: usize = 800;
/// Initial overlap in Unicode scalar values between consecutive windows.
pub const DEFAULT_CHUNK_OVERLAP: usize = 120;

/// Where a section came from in its source document.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum SourceLocation {
    /// One-based physical page number from a PDF.
    Page(u32),
    /// Shared section heading text, or the document stem for unheaded text.
    Heading(Arc<str>),
}

impl SourceLocation {
    /// Builds a heading location with shared heading storage.
    pub fn heading(text: impl Into<Arc<str>>) -> Self {
        Self::Heading(text.into())
    }
}

impl fmt::Debug for SourceLocation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page(page) => formatter.debug_tuple("Page").field(page).finish(),
            Self::Heading(heading) => formatter
                .debug_tuple("Heading")
                .field(&format_args!(
                    "<redacted:{} chars>",
                    heading.chars().count()
                ))
                .finish(),
        }
    }
}

/// One ordered, nonblank chunk draft ready for embedding and storage.
#[derive(Clone, PartialEq, Eq)]
pub struct ChunkDraft {
    /// Source location inherited from the section; clone shares heading data.
    pub location: SourceLocation,
    /// Exact original text slice for this window.
    pub text: String,
}

impl fmt::Debug for ChunkDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChunkDraft")
            .field("location", &self.location)
            .field("text_len", &self.text.chars().count())
            .finish()
    }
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
    let shared_location = location.clone();
    let chunks = SectionWindows::new(text, window, overlap)?
        .map(|slice| ChunkDraft {
            location: shared_location.clone(),
            text: slice.to_owned(),
        })
        .collect();
    Ok(chunks)
}

/// Streaming nonblank window iterator shared by split_section callers that
/// enforce an external document budget.
pub(crate) struct SectionWindows<'a> {
    text: &'a str,
    boundaries: Vec<usize>,
    scalar_count: usize,
    window: usize,
    step: usize,
    start: usize,
    finished: bool,
}

impl<'a> SectionWindows<'a> {
    pub(crate) fn new(text: &'a str, window: usize, overlap: usize) -> Result<Self, WindowError> {
        if window == 0 || overlap >= window {
            return Err(WindowError::InvalidWindow);
        }
        let mut boundaries: Vec<usize> = text.char_indices().map(|(index, _)| index).collect();
        boundaries.push(text.len());
        let scalar_count = boundaries.len().saturating_sub(1);
        Ok(Self {
            text,
            boundaries,
            scalar_count,
            window,
            step: window - overlap,
            start: 0,
            finished: false,
        })
    }
}

impl<'a> Iterator for SectionWindows<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        while !self.finished {
            let end = self
                .start
                .saturating_add(self.window)
                .min(self.scalar_count);
            let slice = &self.text[self.boundaries[self.start]..self.boundaries[end]];
            if end == self.scalar_count {
                self.finished = true;
            } else {
                self.start += self.step;
            }
            if !slice.trim().is_empty() {
                return Some(slice);
            }
        }
        None
    }
}
