use std::fs::{self, File};
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use tutor_core::{
    DocumentFormat, MAX_CHUNKS, MAX_DOCUMENT_BYTES, MAX_EXTRACTED_SCALARS, ReadError,
    SourceLocation, SourceSection, WindowError, extract_sections, read_file_snapshot,
    read_sections, window_sections,
};

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("rag")
        .join(name)
}

fn write_fixture(directory: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = directory.path().join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture parent");
    }
    fs::write(&path, bytes).expect("write fixture");
    path
}

#[test]
fn pdf_reader_preserves_one_based_pages_across_blank_page() {
    let path = fixture_path("page_gap.pdf");
    let snapshot = read_file_snapshot(&path).expect("pdf snapshot");
    assert_eq!(snapshot.display_name, "page_gap.pdf");
    assert_eq!(snapshot.format, DocumentFormat::Pdf);
    assert!(!snapshot.bytes.is_empty());

    let sections = extract_sections(&snapshot).expect("pdf sections");
    assert_eq!(
        sections
            .iter()
            .map(|section| section.location.clone())
            .collect::<Vec<_>>(),
        vec![SourceLocation::Page(1), SourceLocation::Page(3)]
    );
    assert_eq!(sections[0].text, "Page one: derivative definition.");
    assert_eq!(sections[1].text, "Page three: power rule.");
    assert!(
        sections
            .iter()
            .all(|section| !section.text.contains("Page two"))
    );

    let chunks = window_sections(&sections, 800, 120).expect("windowed pdf");
    assert!(
        chunks
            .iter()
            .any(|chunk| chunk.location == SourceLocation::Page(1))
    );
    assert!(
        chunks
            .iter()
            .any(|chunk| chunk.location == SourceLocation::Page(3))
    );
    assert!(
        chunks
            .iter()
            .all(|chunk| chunk.location != SourceLocation::Page(2))
    );
}

#[test]
fn pdf_graphics_only_document_is_rejected_as_no_text() {
    let error = read_sections(&fixture_path("graphics_only.pdf")).expect_err("no text pdf");
    assert_eq!(error, ReadError::NoText);
    assert_eq!(error.code(), "RAG_NO_TEXT");
}

#[test]
fn pdf_encrypted_and_malformed_documents_fail_clearly() {
    let encrypted = read_sections(&fixture_path("encrypted.pdf")).expect_err("encrypted pdf");
    assert_eq!(encrypted, ReadError::EncryptedPdf);
    assert_eq!(encrypted.code(), "RAG_PDF_ENCRYPTED");

    let directory = TempDir::new().expect("temp dir");
    let malformed = write_fixture(&directory, "malformed.pdf", b"%PDF-1.7\nnot a real pdf");
    let unreadable = read_sections(&malformed).expect_err("malformed pdf");
    assert_eq!(unreadable, ReadError::UnreadablePdf);
    assert_eq!(unreadable.code(), "RAG_PDF_UNREADABLE");
    assert!(!unreadable.to_string().contains("malformed.pdf"));
}

#[test]
fn markdown_splits_at_headings_and_ignores_fenced_code_headings() {
    let directory = TempDir::new().expect("temp dir");
    let markdown = "# Limits\n\nA limit describes approach.\n\n```markdown\n# Not a heading inside a fence\nstill code\n```\n\n## Derivative definition\n\nA derivative measures instantaneous change.\n\n## Derivative definition\n\n~~~text\n## Also not a heading\n~~~\n\nRepeated heading body.\n";
    let path = write_fixture(&directory, "lesson.md", markdown.as_bytes());
    let snapshot = read_file_snapshot(&path).expect("markdown snapshot");
    assert_eq!(snapshot.format, DocumentFormat::Markdown);
    let sections = extract_sections(&snapshot).expect("markdown sections");
    assert_eq!(
        sections
            .iter()
            .map(|section| section.location.clone())
            .collect::<Vec<_>>(),
        vec![
            SourceLocation::Heading("Limits".into()),
            SourceLocation::Heading("Derivative definition".into()),
            SourceLocation::Heading("Derivative definition".into()),
        ]
    );
    assert!(sections[0].text.starts_with("A limit describes approach."));
    assert!(sections[0].text.contains("# Not a heading inside a fence"));
    assert!(sections[0].text.contains("still code"));
    assert_eq!(
        sections[1].text,
        "A derivative measures instantaneous change."
    );
    assert!(sections[2].text.contains("## Also not a heading"));
    assert!(sections[2].text.contains("Repeated heading body."));
    assert!(
        sections
            .iter()
            .all(|section| !matches!(section.location, SourceLocation::Heading(ref value) if value.contains("Not a heading") || value.contains("Also not a heading")))
    );
}

#[test]
fn markdown_preamble_and_unheaded_text_use_file_stem_heading() {
    let directory = TempDir::new().expect("temp dir");
    let preamble_path = write_fixture(
        &directory,
        "notes.md",
        b"Preamble before headings.\n\n# First section\n\nFirst body.\n",
    );
    let preamble = read_sections(&preamble_path).expect("preamble sections");
    assert_eq!(
        preamble
            .iter()
            .map(|section| section.location.clone())
            .collect::<Vec<_>>(),
        vec![
            SourceLocation::Heading("notes".into()),
            SourceLocation::Heading("First section".into()),
        ]
    );
    assert_eq!(preamble[0].text, "Preamble before headings.");
    assert_eq!(preamble[1].text, "First body.");

    let unheaded_path = write_fixture(
        &directory,
        "plain.markdown",
        b"Just one headingless section.\n\nWith two paragraphs.\n",
    );
    let unheaded = read_sections(&unheaded_path).expect("unheaded sections");
    assert_eq!(unheaded.len(), 1);
    assert_eq!(
        unheaded[0].location,
        SourceLocation::Heading("plain".into())
    );
    assert_eq!(
        unheaded[0].text,
        "Just one headingless section.\n\nWith two paragraphs."
    );
}

#[test]
fn plain_txt_is_one_section_with_file_stem_and_explicit_headings_split() {
    let directory = TempDir::new().expect("temp dir");
    let plain_path = write_fixture(
        &directory,
        "plain.txt",
        b"Derivative notes.\nSecond line.\n",
    );
    let snapshot = read_file_snapshot(&plain_path).expect("txt snapshot");
    assert_eq!(snapshot.format, DocumentFormat::Txt);
    let plain = extract_sections(&snapshot).expect("plain txt");
    assert_eq!(
        plain,
        vec![SourceSection {
            location: SourceLocation::Heading("plain".into()),
            text: "Derivative notes.\nSecond line.".to_string(),
        }]
    );

    let headed_path = write_fixture(
        &directory,
        "topics.txt",
        b"# Limits\n\nA limit.\n\n## Power rule\n\nPower body.\n",
    );
    let headed = read_sections(&headed_path).expect("headed txt");
    assert_eq!(
        headed
            .iter()
            .map(|section| section.location.clone())
            .collect::<Vec<_>>(),
        vec![
            SourceLocation::Heading("Limits".into()),
            SourceLocation::Heading("Power rule".into()),
        ]
    );
    assert_eq!(headed[0].text, "A limit.");
    assert_eq!(headed[1].text, "Power body.");
}

#[test]
fn markdown_and_txt_blank_or_empty_documents_have_no_text() {
    let directory = TempDir::new().expect("temp dir");
    for (name, content) in [
        ("empty.md", &b""[..]),
        ("blank.md", &b" \n\t\r\n"[..]),
        ("empty.txt", &b""[..]),
        ("blank.txt", &b"\n\n   \n"[..]),
    ] {
        let path = write_fixture(&directory, name, content);
        assert_eq!(
            read_sections(&path).expect_err("blank document"),
            ReadError::NoText
        );
    }
}

#[test]
fn invalid_utf8_is_rejected_for_markdown_and_txt() {
    let directory = TempDir::new().expect("temp dir");
    for name in ["bad.md", "bad.txt"] {
        let path = write_fixture(&directory, name, &[0xFF, 0xFE, 0xFD]);
        let error = read_sections(&path).expect_err("invalid utf8");
        assert_eq!(error, ReadError::InvalidEncoding);
        assert_eq!(error.code(), "RAG_INVALID_ENCODING");
    }
}

#[test]
fn utf8_bom_is_accepted_before_heading_detection() {
    let directory = TempDir::new().expect("temp dir");
    let path = write_fixture(&directory, "bom.md", "\u{feff}# Limits\n\nBody.".as_bytes());
    let sections = read_sections(&path).expect("bom markdown");
    assert_eq!(sections.len(), 1);
    assert_eq!(
        sections[0].location,
        SourceLocation::Heading("Limits".into())
    );
    assert_eq!(sections[0].text, "Body.");
}

#[test]
fn file_snapshot_rejects_unsupported_missing_directory_and_large_files() {
    let directory = TempDir::new().expect("temp dir");
    let unsupported = write_fixture(&directory, "notes.docx", b"not supported");
    assert_eq!(
        read_file_snapshot(&unsupported).expect_err("unsupported"),
        ReadError::UnsupportedFormat
    );

    assert_eq!(
        read_file_snapshot(&directory.path().join("missing.pdf")).expect_err("missing"),
        ReadError::UnreadableFile
    );

    let directory_path = directory.path().join("folder.md");
    fs::create_dir(&directory_path).expect("create directory fixture");
    assert_eq!(
        read_file_snapshot(&directory_path).expect_err("directory"),
        ReadError::UnreadableFile
    );

    let huge = write_fixture(&directory, "huge.txt", b"");
    File::options()
        .write(true)
        .open(&huge)
        .expect("open huge fixture")
        .set_len((MAX_DOCUMENT_BYTES as u64) + 1)
        .expect("set huge length");
    let error = read_file_snapshot(&huge).expect_err("too large");
    assert_eq!(error, ReadError::FileTooLarge);
    assert_eq!(error.code(), "RAG_FILE_TOO_LARGE");
}

#[test]
fn text_and_chunk_limits_are_enforced() {
    let directory = TempDir::new().expect("temp dir");
    let huge_text = write_fixture(
        &directory,
        "huge-scalars.txt",
        "é".repeat(MAX_EXTRACTED_SCALARS + 1).as_bytes(),
    );
    let snapshot = read_file_snapshot(&huge_text).expect("huge snapshot under 20 MiB");
    assert_eq!(
        extract_sections(&snapshot).expect_err("scalar limit"),
        ReadError::TooManyScalars
    );

    let many_chars = write_fixture(
        &directory,
        "many-chunks.txt",
        "a".repeat(MAX_CHUNKS + 1).as_bytes(),
    );
    let sections = read_sections(&many_chars).expect("many chars sections");
    let error = window_sections(&sections, 1, 0).expect_err("chunk limit");
    assert_eq!(error, ReadError::TooManyChunks);
    assert_eq!(error.code(), "RAG_CHUNK_LIMIT");

    let at_limit_text = write_fixture(
        &directory,
        "limit-chunks.txt",
        "a".repeat(MAX_CHUNKS).as_bytes(),
    );
    let at_limit_sections = read_sections(&at_limit_text).expect("limit sections");
    let chunks = window_sections(&at_limit_sections, 1, 0).expect("at chunk limit");
    assert_eq!(chunks.len(), MAX_CHUNKS);
}

#[test]
fn window_sections_propagates_invalid_window_and_section_locations() {
    let sections = vec![
        SourceSection {
            location: SourceLocation::Page(1),
            text: "abcdef".to_string(),
        },
        SourceSection {
            location: SourceLocation::Page(3),
            text: "ghij".to_string(),
        },
    ];
    let error = window_sections(&sections, 0, 0).expect_err("invalid window");
    assert_eq!(error, ReadError::InvalidWindow(WindowError::InvalidWindow));
    assert_eq!(error.code(), "RAG_INVALID_WINDOW");

    let chunks = window_sections(&sections, 4, 2).expect("boundaries");
    assert_eq!(
        chunks
            .iter()
            .map(|chunk| chunk.location.clone())
            .collect::<Vec<_>>(),
        vec![
            SourceLocation::Page(1),
            SourceLocation::Page(1),
            SourceLocation::Page(3),
        ]
    );
    assert_eq!(
        chunks
            .iter()
            .map(|chunk| chunk.text.as_str())
            .collect::<Vec<_>>(),
        vec!["abcd", "cdef", "ghij"]
    );
}

#[test]
fn snapshot_keeps_display_name_only_and_debug_hides_path_and_content() {
    let directory = TempDir::new().expect("temp dir");
    let content = b"private study text that must not appear in debug output";
    let path = write_fixture(&directory, "secret/notes.md", content);
    let snapshot = read_file_snapshot(&path).expect("snapshot");
    assert_eq!(snapshot.display_name, "notes.md");
    assert_eq!(snapshot.bytes, content);
    let debug = format!("{snapshot:?}");
    assert!(debug.contains("notes.md"));
    assert!(!debug.contains("secret"));
    assert!(!debug.contains(directory.path().to_str().expect("temp path")));
    assert!(!debug.contains("private study text"));
    assert!(debug.contains("bytes_len"));

    let missing_path = directory.path().join("secret/missing.pdf");
    let error = read_file_snapshot(&missing_path).expect_err("missing");
    assert_eq!(error, ReadError::UnreadableFile);
    assert!(!error.to_string().contains("missing.pdf"));
    assert!(!format!("{error:?}").contains("secret"));
}

#[test]
fn markdown_and_txt_preserve_indentation_tabs_and_hard_breaks() {
    let directory = TempDir::new().expect("temp dir");
    let markdown = "# Code\n\n    let x = 1;\n    let y = 2;\n";
    let markdown_path = write_fixture(&directory, "code.md", markdown.as_bytes());
    let markdown_sections = read_sections(&markdown_path).expect("markdown code");
    assert_eq!(
        markdown_sections[0].location,
        SourceLocation::Heading("Code".into())
    );
    assert_eq!(markdown_sections[0].text, "    let x = 1;\n    let y = 2;");
    let markdown_chunks = window_sections(&markdown_sections, 800, 120).expect("markdown chunks");
    assert_eq!(markdown_chunks[0].text, "    let x = 1;\n    let y = 2;");

    let txt = "\n\n\tlet y = 2;\n    let x = 1;\n\n";
    let txt_path = write_fixture(&directory, "indented.txt", txt.as_bytes());
    let txt_sections = read_sections(&txt_path).expect("txt code");
    assert_eq!(txt_sections[0].text, "\tlet y = 2;\n    let x = 1;");
    let txt_chunks = window_sections(&txt_sections, 800, 120).expect("txt chunks");
    assert_eq!(txt_chunks[0].text, "\tlet y = 2;\n    let x = 1;");

    let hard_break = "# Break\n\nline one  \nline two\n";
    let hard_break_path = write_fixture(&directory, "break.md", hard_break.as_bytes());
    let hard_break_sections = read_sections(&hard_break_path).expect("hard break");
    assert_eq!(hard_break_sections[0].text, "line one  \nline two");
    let hard_break_chunks =
        window_sections(&hard_break_sections, 10, 0).expect("hard break chunks");
    assert_eq!(hard_break_chunks[0].text, "line one  ");
}

#[test]
fn window_sections_shares_heading_storage_across_chunks() {
    let location = SourceLocation::Heading("Shared window heading".into());
    let sections = vec![SourceSection {
        location,
        text: "abcdefghij".to_string(),
    }];
    let chunks = window_sections(&sections, 4, 2).expect("windowed shared heading");
    assert!(chunks.len() > 2);
    let pointers: Vec<usize> = chunks
        .iter()
        .map(|chunk| match &chunk.location {
            SourceLocation::Heading(text) => {
                let text: &str = text.as_ref();
                text.as_ptr() as usize
            }
            SourceLocation::Page(_) => panic!("expected heading location"),
        })
        .collect();
    assert!(
        pointers.windows(2).all(|pair| pair[0] == pair[1]),
        "window_sections chunks must share one heading buffer"
    );
}

#[test]
fn blank_only_sections_are_skipped_without_trimming_indented_body() {
    let directory = TempDir::new().expect("temp dir");
    let markdown = "# Empty\n\n   \n\t\n# Next\n\n\tindented\n\nline one  \nline two\n";
    let path = write_fixture(&directory, "blank-sections.md", markdown.as_bytes());
    let sections = read_sections(&path).expect("blank section markdown");
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].location, SourceLocation::Heading("Next".into()));
    assert_eq!(sections[0].text, "\tindented\n\nline one  \nline two");

    let blank_only = write_fixture(&directory, "blank-only.md", b"# Empty\n\n   \n\t\n");
    assert_eq!(
        read_sections(&blank_only).expect_err("blank-only sections"),
        ReadError::NoText
    );
}

#[test]
fn debug_output_redacts_section_heading_chunk_text_and_heading() {
    let heading_sentinel = "SENTINEL_HEADING_7f3c9a";
    let text_sentinel = "SENTINEL_TEXT_2b8e4d";
    let section = SourceSection {
        location: SourceLocation::Heading(heading_sentinel.into()),
        text: format!("{text_sentinel}\n    indented line"),
    };
    let section_debug = format!("{section:?}");
    assert!(!section_debug.contains(heading_sentinel));
    assert!(!section_debug.contains(text_sentinel));
    assert!(section_debug.contains("SourceSection"));

    let location_debug = format!("{:?}", section.location);
    assert!(!location_debug.contains(heading_sentinel));

    let chunks = window_sections(std::slice::from_ref(&section), 800, 120).expect("debug chunks");
    let chunk_debug = format!("{:?}", chunks[0]);
    assert!(!chunk_debug.contains(heading_sentinel));
    assert!(!chunk_debug.contains(text_sentinel));
    assert!(chunk_debug.contains("ChunkDraft"));
}

#[test]
fn format_detection_is_case_insensitive_and_rejects_unknown_extensions() {
    assert_eq!(
        DocumentFormat::from_path(Path::new("NOTES.PDF")),
        Some(DocumentFormat::Pdf)
    );
    assert_eq!(
        DocumentFormat::from_path(Path::new("guide.MD")),
        Some(DocumentFormat::Markdown)
    );
    assert_eq!(
        DocumentFormat::from_path(Path::new("book.markdown")),
        Some(DocumentFormat::Markdown)
    );
    assert_eq!(
        DocumentFormat::from_path(Path::new("plain.TXT")),
        Some(DocumentFormat::Txt)
    );
    assert_eq!(DocumentFormat::from_path(Path::new("slides.pptx")), None);
    assert_eq!(DocumentFormat::from_path(Path::new("README")), None);
}
