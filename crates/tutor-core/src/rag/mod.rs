//! M6 study-material retrieval and grounded-answer domain logic.
//!
//! The module is pure Rust and independent of Tauri. Ingestion, storage,
//! embedding and retrieval tasks build on the section-windowing primitives
//! exported here.

pub mod readers;
pub mod windowing;

pub use readers::{
    DocumentFormat, FileSnapshot, MAX_CHUNKS, MAX_DOCUMENT_BYTES, MAX_EXTRACTED_SCALARS, ReadError,
    SourceSection, extract_sections, read_file_snapshot, read_sections, window_sections,
};
pub use windowing::{
    ChunkDraft, DEFAULT_CHUNK_OVERLAP, DEFAULT_CHUNK_WINDOW, SourceLocation, WindowError,
    split_section,
};
