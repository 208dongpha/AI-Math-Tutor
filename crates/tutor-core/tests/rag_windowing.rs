use tutor_core::{
    ChunkDraft, DEFAULT_CHUNK_OVERLAP, DEFAULT_CHUNK_WINDOW, SourceLocation, WindowError,
    split_section,
};

fn texts(chunks: &[ChunkDraft]) -> Vec<&str> {
    chunks.iter().map(|chunk| chunk.text.as_str()).collect()
}

#[test]
fn empty_and_blank_sections_produce_no_chunks() {
    let locations = [
        SourceLocation::Page(1),
        SourceLocation::Heading("Introduction".into()),
    ];
    for location in locations {
        for text in ["", "   ", "\n\t\r\n", "\u{2003}\u{2003}\t"] {
            let chunks = split_section(&location, text, 4, 1).expect("valid window on blank text");
            assert!(chunks.is_empty(), "blank text should not produce chunks");
        }
    }
}

#[test]
fn exact_fit_and_shorter_text_return_one_exact_chunk() {
    let page = SourceLocation::Page(3);
    let exact = split_section(&page, "abcdef", 6, 2).expect("exact fit");
    assert_eq!(
        exact,
        vec![ChunkDraft {
            location: SourceLocation::Page(3),
            text: "abcdef".to_string(),
        }]
    );
    let shorter = split_section(&page, "abc", 6, 2).expect("shorter than window");
    assert_eq!(texts(&shorter), vec!["abc"]);
    assert_eq!(shorter[0].location, page);
}

#[test]
fn windows_count_unicode_scalar_values_and_repeat_overlap() {
    let text = "Đạo∑😀abc";
    assert_eq!(text.chars().count(), 8);
    let heading = SourceLocation::Heading("Đạo hàm".into());
    let chunks = split_section(&heading, text, 5, 2).expect("unicode window");
    assert_eq!(texts(&chunks), vec!["Đạo∑😀", "∑😀abc"]);
    assert!(chunks.iter().all(|chunk| chunk.location == heading));
    assert!(chunks.iter().all(|chunk| chunk.text.chars().count() == 5));
    assert!(chunks[0].text.ends_with("∑😀"));
    assert!(chunks[1].text.starts_with("∑😀"));
}

#[test]
fn sliding_windows_are_ordered_and_stop_at_the_first_end_reaching_window() {
    let page = SourceLocation::Page(1);
    let overlapped = split_section(&page, "0123456789", 4, 2).expect("overlapped");
    assert_eq!(texts(&overlapped), vec!["0123", "2345", "4567", "6789"]);

    let non_overlapping = split_section(&page, "0123456789", 4, 0).expect("no overlap");
    assert_eq!(texts(&non_overlapping), vec!["0123", "4567", "89"]);

    let maximum_overlap = split_section(&page, "abcd", 3, 2).expect("overlap = window - 1");
    assert_eq!(texts(&maximum_overlap), vec!["abc", "bcd"]);
}

#[test]
fn whitespace_only_windows_are_skipped_and_nonblank_slices_are_exact() {
    let page = SourceLocation::Page(2);
    let chunks = split_section(&page, "   abc def   ", 3, 0).expect("valid window");
    assert_eq!(texts(&chunks), vec!["abc", " de", "f  "]);

    let unicode_blank = split_section(&page, "\u{2003}\u{2003}abc", 2, 0).expect("unicode blank");
    assert_eq!(texts(&unicode_blank), vec!["ab", "c"]);
}

#[test]
fn rejects_invalid_window_parameters_before_splitting() {
    for text in ["", "abcdef"] {
        for (window, overlap) in [(0, 0), (0, 1), (1, 1), (4, 4), (4, 5)] {
            let error = split_section(&SourceLocation::Page(1), text, window, overlap)
                .expect_err("invalid window must be rejected");
            assert_eq!(error, WindowError::InvalidWindow);
        }
    }

    let huge =
        split_section(&SourceLocation::Page(1), "abc", usize::MAX, 0).expect("huge valid window");
    assert_eq!(texts(&huge), vec!["abc"]);
    let single = split_section(&SourceLocation::Page(1), "abc", 1, 0).expect("single scalars");
    assert_eq!(texts(&single), vec!["a", "b", "c"]);
}

#[test]
fn sections_never_mix_text_or_locations_across_pages_or_headings() {
    let first =
        split_section(&SourceLocation::Page(1), "first page ending", 8, 3).expect("first page");
    let second =
        split_section(&SourceLocation::Page(2), "second page content", 8, 3).expect("second page");
    let heading = split_section(
        &SourceLocation::Heading("Power rule".into()),
        "power rule section",
        8,
        3,
    )
    .expect("heading section");

    assert!(!first.is_empty());
    assert!(!second.is_empty());
    assert!(!heading.is_empty());
    assert!(
        first
            .iter()
            .all(|chunk| chunk.location == SourceLocation::Page(1))
    );
    assert!(
        second
            .iter()
            .all(|chunk| chunk.location == SourceLocation::Page(2))
    );
    assert!(
        heading
            .iter()
            .all(|chunk| { chunk.location == SourceLocation::Heading("Power rule".into()) })
    );
    let first_source = "first page ending";
    let second_source = "second page content";
    let heading_source = "power rule section";
    assert!(
        first
            .iter()
            .all(|chunk| first_source.contains(chunk.text.as_str()))
    );
    assert!(
        second
            .iter()
            .all(|chunk| second_source.contains(chunk.text.as_str()))
    );
    assert!(
        heading
            .iter()
            .all(|chunk| heading_source.contains(chunk.text.as_str()))
    );
    assert!(first.iter().all(|chunk| !chunk.text.contains("second")));
    assert!(second.iter().all(|chunk| !chunk.text.contains("first")));
    assert!(heading.iter().all(|chunk| !chunk.text.contains("first")));
}

#[test]
fn default_window_settings_match_approved_engineering_values() {
    assert_eq!(DEFAULT_CHUNK_WINDOW, 800);
    assert_eq!(DEFAULT_CHUNK_OVERLAP, 120);
    let chunks = split_section(
        &SourceLocation::Page(1),
        "abc",
        DEFAULT_CHUNK_WINDOW,
        DEFAULT_CHUNK_OVERLAP,
    )
    .expect("default window settings are valid");
    assert_eq!(texts(&chunks), vec!["abc"]);
}

#[test]
fn heading_locations_are_shared_across_chunks() {
    let heading = "Shared heading text repeated across many chunk drafts";
    let location = SourceLocation::Heading(heading.into());
    let body = "x".repeat(120);
    let chunks = split_section(&location, &body, 10, 2).expect("heading chunks");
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
        "all chunks must share one heading buffer"
    );
}
