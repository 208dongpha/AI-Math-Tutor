//! M6 study-material retrieval and grounded-answer domain logic.
//!
//! The module is pure Rust and independent of Tauri. Ingestion, storage,
//! embedding and retrieval tasks build on the section-windowing primitives
//! exported here.

pub mod windowing;

pub use windowing::{
    ChunkDraft, DEFAULT_CHUNK_OVERLAP, DEFAULT_CHUNK_WINDOW, SourceLocation, WindowError,
    split_section,
};
