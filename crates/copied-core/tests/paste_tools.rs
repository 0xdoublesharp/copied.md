use copied_core::{ConversionOptions, CopyTarget::*, FormatProfile, PreparedMarkdown, SplitError};

fn source(value: &str) -> PreparedMarkdown {
    PreparedMarkdown::new(value, ConversionOptions::default())
}

#[test]
fn profile_changes_structure_before_rendering_and_preserves_code() {
    let profile = FormatProfile {
        plain_headings: true,
        compact: true,
        dashes: true,
        cleanup: true,
        link_labels: true,
        table_rows: true,
    };
    let cleaned = |md| PreparedMarkdown::with_profile(md, ConversionOptions::default(), profile);
    let doc = cleaned(
        "````markdown\n## **Garden**\n\n• Tea\n•\u{a0}Toast\n\n[link](https://example.org)\n\n```sh\n  • literal\n```\n````",
    );
    assert_eq!(
        doc.convert(PlainText).representations.plain,
        "Garden\n- Tea\n- Toast\nlink\n  • literal"
    );
    let html = doc.convert(RichText).representations.html.unwrap();
    assert!(html.contains("<ul") && !html.contains("href=") && !html.contains("<strong>"));
    assert_eq!(
        cleaned("a | b\n---|---\nx | y")
            .convert(PlainText)
            .representations
            .plain,
        "- a · b\n- x · y"
    );
    for md in [
        "```md\n• Tea",
        "```md\n• Tea\n```\n\n```md\n• Cake\n```",
        "`• Tea`",
        "•Tea",
    ] {
        assert!(
            cleaned(md)
                .convert(PlainText)
                .representations
                .plain
                .starts_with('•')
        );
    }
}

#[test]
fn split_counts_reopened_fences_and_ordered_markers() {
    let parts = source("9. Dig\n\n10. Sow").split(Telegram, 7).unwrap();
    assert_eq!(parts[0].representations.plain, "9. Dig");
    assert_eq!(parts[1].representations.plain, "10. Sow");
    let doc = source("```sh\n  echo hi\n  echo bye\n```");
    let parts = doc.split(Telegram, 20).unwrap();
    assert_eq!(parts[0].representations.plain, "```sh\n  echo hi\n```");
    assert_eq!(parts[1].representations.plain, "```sh\n  echo bye\n```");
    assert_eq!(doc.split(Telegram, 18), Err(SplitError::TooLong));
}

#[test]
fn split_is_bounded_and_atomic() {
    let doc = source("one two three four five six");
    assert_eq!(doc.split(PlainText, 0), Err(SplitError::InvalidLimit));
    assert_eq!(
        doc.split(PlainText, 27).unwrap(),
        vec![doc.convert(PlainText)]
    );
    assert_eq!(
        doc.split(PlainText, 9)
            .unwrap()
            .into_iter()
            .map(|p| p.representations.plain)
            .collect::<Vec<_>>(),
        ["one two", "three", "four five", "six"]
    );
    assert_eq!(
        source("a\n\n# too long").split(PlainText, 3),
        Err(SplitError::TooLong)
    );
    assert_eq!(
        source(&"a ".repeat(130)).split(PlainText, 1),
        Err(SplitError::TooMany)
    );
    assert_eq!(
        source("[label](https://example.org)").split(Discord, 4),
        Err(SplitError::TooLong)
    );
    for value in [
        "Cover <span data-spoiler='true'>frost</span>",
        "one ||private words||",
    ] {
        assert_eq!(
            source(value).split(Telegram, 5),
            Err(SplitError::UnsafeBoundary)
        );
    }
    let doc = source("👩‍🌾 tea\n\n👩‍🌾 sow");
    let parts = doc.split(Twitter, 6).unwrap();
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|p| p.metrics.output_length == 6));
}

#[test]
fn loose_literal_bullets_and_formatted_paragraphs() {
    let profile = FormatProfile {
        cleanup: true,
        ..Default::default()
    };
    let doc = PreparedMarkdown::with_profile(
        "• Tea\n\n• Toast\n\n## Garden",
        ConversionOptions::default(),
        profile,
    );
    assert_eq!(
        doc.convert(Telegram).representations.plain,
        "• Tea\n• Toast\n\n**Garden**"
    );
    for (md, expected) in [
        ("**one two three**", vec!["**one two**", "**three**"]),
        ("one **two** three", vec!["one **two**", "three"]),
    ] {
        let parts = source(md).split(Telegram, 11).unwrap();
        assert_eq!(
            parts
                .iter()
                .map(|part| part.representations.plain.as_str())
                .collect::<Vec<_>>(),
            expected
        );
    }
    let parts = source("one [two words](https://example.org) three")
        .split(RichText, 33)
        .unwrap();
    assert!(parts.iter().any(|p| {
        p.representations
            .html
            .as_deref()
            .unwrap()
            .contains(">two words</a>")
    }));
}
