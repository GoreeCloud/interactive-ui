//! Reading interfaces out of a model's reply.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use interactive_ui_core::{ReplyPart, ReplyReader};
use std::path::Path;
use support::Random;

/// Parts with neighbours of the same kind joined.
fn read<'a>(pieces: impl Iterator<Item = &'a str>) -> Vec<ReplyPart> {
    let mut reader = ReplyReader::new();
    let mut parts = Vec::new();
    for piece in pieces {
        parts.extend(reader.push(piece));
    }
    parts.extend(reader.end());
    assert_eq!(reader.push("more"), [], "text after the end is ignored");
    let mut joined: Vec<ReplyPart> = Vec::new();
    for part in parts {
        match (joined.last_mut(), &part) {
            (Some(ReplyPart::Text(a)), ReplyPart::Text(b))
            | (Some(ReplyPart::Source(a)), ReplyPart::Source(b)) => a.push_str(b),
            _ => joined.push(part),
        }
    }
    joined
}

fn whole(text: &str) -> Vec<ReplyPart> {
    read(std::iter::once(text))
}

fn text(s: &str) -> ReplyPart {
    ReplyPart::Text(s.into())
}

fn source(s: &str) -> ReplyPart {
    ReplyPart::Source(s.into())
}

#[test]
fn text_and_interfaces_come_in_order() {
    assert_eq!(
        whole("Hi\n\n```iui\nA\nB\n```\nBye"),
        [
            text("Hi\n\n"),
            ReplyPart::Start,
            source("A\nB\n"),
            ReplyPart::End,
            text("Bye")
        ]
    );
}

#[test]
fn fences_are_read_as_markdown_reads_them() {
    let interface = |s: &str| {
        let parts = whole(s);
        parts.contains(&ReplyPart::Start)
    };
    for yes in [
        "```iui\nA\n```",
        "``` iui\nA\n```",
        "```IUI title\nA\n```",
        "   ```iui\nA\n   ```",
        "~~~iui\nA\n~~~",
        "````iui\nA\n````",
        "```iui\r\nA\r\n```\r\n",
    ] {
        assert!(interface(yes), "{yes:?}");
        assert_eq!(whole(yes).last(), Some(&ReplyPart::End), "{yes:?}");
    }
    for no in [
        "",
        "```iui",
        "`iui`",
        "``iui\nA\n``",
        "Use ```iui\nA",
        "    ```iui\nA\n    ```",
        "```iuix\nA\n```",
        "```json\nA\n```",
        "```iui``` marks an interface",
        "````markdown\n```iui\nA\n```\n````",
        "~~~\n```iui\nA\n```\n~~~",
    ] {
        assert_eq!(
            whole(no),
            if no.is_empty() {
                vec![]
            } else {
                vec![text(no)]
            },
            "{no:?}"
        );
    }
}

#[test]
fn only_a_matching_fence_ends_an_interface() {
    assert_eq!(
        whole("````iui\n```\n~~~~\n``` x\n````  \n"),
        [
            ReplyPart::Start,
            source("```\n~~~~\n``` x\n"),
            ReplyPart::End
        ]
    );
    // The reply stopped early. The compiler then reports the source as cut off.
    assert_eq!(
        whole("```iui\nA {"),
        [ReplyPart::Start, source("A {"), ReplyPart::End]
    );
}

#[test]
fn text_is_shown_without_waiting_for_the_line_to_end() {
    let mut reader = ReplyReader::new();
    assert_eq!(reader.push("Hel"), [text("Hel")]);
    assert_eq!(reader.push("lo\n``"), [text("lo\n")]);
    assert_eq!(reader.push("code``"), [text("``code``")]);
    assert_eq!(reader.push("\n```i"), [text("\n")]);
    assert_eq!(reader.push("ui\nA"), [ReplyPart::Start, source("A")]);
}

#[test]
fn what_is_kept_back_and_the_number_of_interfaces_are_limited() {
    let long = format!("```{}", "x".repeat(400));
    let mut reader = ReplyReader::new();
    let shown: usize = reader
        .push(&long)
        .iter()
        .map(|p| match p {
            ReplyPart::Text(t) => t.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(shown, long.len());

    let many = "```iui\nA\n```\n".repeat(40);
    let parts = whole(&many);
    assert_eq!(parts.iter().filter(|p| **p == ReplyPart::Start).count(), 16);
    assert_eq!(parts.last(), Some(&text(&"```iui\nA\n```\n".repeat(24))));
}

#[test]
fn every_split_gives_the_same_result() {
    let mut random = Random(0x1e9);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/replies");
    let mut replies: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    assert!(replies.len() >= 10);
    // Generated replies made of the pieces that matter to the reader.
    let bits = [
        "`", "``", "```", "````", "~~~", "iui", " ", "   ", "\n", "\r\n", "A", "é", "```iui\n",
        "\n```\n",
    ];
    for _ in 0..3_000 {
        let length = random.below(14);
        replies.push(
            (0..length)
                .map(|_| bits[random.below(bits.len())])
                .collect(),
        );
    }
    for reply in &replies {
        let expected = whole(reply);
        let letters: Vec<String> = reply.chars().map(String::from).collect();
        assert_eq!(
            read(letters.iter().map(String::as_str)),
            expected,
            "{reply:?}"
        );
        let mut rest = reply.as_str();
        let pieces = std::iter::from_fn(|| {
            let end = rest.char_indices().map(|(i, c)| i + c.len_utf8());
            let end = end.take(1 + random.below(9)).last()?;
            let (piece, after) = rest.split_at(end);
            rest = after;
            Some(piece)
        });
        assert_eq!(read(pieces), expected, "{reply:?}");
        // Nothing the model wrote is lost, except the fences of interfaces.
        let kept: usize = expected
            .iter()
            .map(|p| match p {
                ReplyPart::Text(t) | ReplyPart::Source(t) => t.len(),
                _ => 0,
            })
            .sum();
        assert!(kept <= reply.len());
        if !expected.contains(&ReplyPart::Start) {
            assert_eq!(kept, reply.len(), "{reply:?}");
        }
    }
}
