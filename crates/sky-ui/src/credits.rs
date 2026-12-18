// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every credit, from CREDITS.md, for the About panel to show in full: a
//! program installed from the Microsoft Store keeps its files where people
//! cannot easily open them, so the list is built into the program too.
//! The file's Markdown is read into headings, paragraphs, list items and
//! table rows, with link targets, code marks and bold marks taken out.

use std::sync::OnceLock;

/// CREDITS.md, as built into the program.
const CREDITS: &str = include_str!("../../../CREDITS.md");

/// One piece of the credits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A section (level 2) or subsection (level 3) title.
    Heading(u8, String),
    Paragraph(String),
    /// A list item.
    Item(String),
    /// A table row: its cells, the first naming what is credited.
    Row(Vec<String>),
}

/// CREDITS.md's blocks, read once.
pub fn blocks() -> &'static [Block] {
    static BLOCKS: OnceLock<Vec<Block>> = OnceLock::new();
    BLOCKS.get_or_init(|| parse(CREDITS))
}

/// Reads the Markdown CREDITS.md is written in. The document's own title
/// (level 1) and its comment header are left out.
pub fn parse(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    // Text gathered for the paragraph or list item being read.
    let mut open: Option<(bool, String)> = None;
    let mut in_comment = false;
    let mut in_table = false;
    let close = |open: &mut Option<(bool, String)>, blocks: &mut Vec<Block>| {
        if let Some((item, text)) = open.take() {
            let text = inline(&text);
            blocks.push(if item { Block::Item(text) } else { Block::Paragraph(text) });
        }
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if in_comment {
            in_comment = !trimmed.contains("-->");
            continue;
        }
        if trimmed.starts_with("<!--") {
            in_comment = !trimmed.contains("-->");
            continue;
        }
        if trimmed.starts_with('|') {
            close(&mut open, &mut blocks);
            let cells: Vec<String> = trimmed.trim_matches('|').split('|').map(|c| inline(c.trim())).collect();
            let separator = cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':')));
            // The first row of a table names its columns.
            if !in_table || separator {
                in_table = true;
                continue;
            }
            blocks.push(Block::Row(cells));
            continue;
        }
        in_table = false;
        if trimmed.is_empty() {
            close(&mut open, &mut blocks);
            continue;
        }
        if let Some(title) = trimmed.strip_prefix("### ") {
            close(&mut open, &mut blocks);
            blocks.push(Block::Heading(3, inline(title)));
        } else if let Some(title) = trimmed.strip_prefix("## ") {
            close(&mut open, &mut blocks);
            blocks.push(Block::Heading(2, inline(title)));
        } else if trimmed.starts_with("# ") {
            close(&mut open, &mut blocks);
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            close(&mut open, &mut blocks);
            open = Some((true, item.to_string()));
        } else {
            match &mut open {
                Some((_, text)) => {
                    text.push(' ');
                    text.push_str(trimmed);
                }
                None => open = Some((false, trimmed.to_string())),
            }
        }
    }
    close(&mut open, &mut blocks);
    blocks
}

/// Plain text from a line of Markdown: links keep their words, code and
/// bold lose their marks, and an escaped character loses its backslash.
fn inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // [words](target) keeps the words.
        if c == '['
            && let Some(end) = rest.find(']')
            && rest[end + 1..].starts_with('(')
            && let Some(close) = rest[end + 2..].find(')')
        {
            out.push_str(&rest[1..end]);
            rest = &rest[end + 2 + close + 1..];
            continue;
        }
        if rest.starts_with("**") {
            rest = &rest[2..];
            continue;
        }
        if c == '`' {
            rest = &rest[1..];
            continue;
        }
        if c == '\\' && rest.len() > 1 {
            rest = &rest[1..];
            let next = rest.chars().next().unwrap_or(' ');
            out.push(next);
            rest = &rest[next.len_utf8()..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_reads_as_plain_blocks() {
        let text = "<!--\nheader\n-->\n\n# Title\n\nOne **bold** line\nand [a link](https://x.org) with `code`.\n\n\
                    ## Section\n\n- An item\n  that wraps.\n- Another\n\n| A | B |\n|---|---|\n| [one](u) | two |\n\
                    | three | four |\n";
        assert_eq!(
            parse(text),
            [
                Block::Paragraph("One bold line and a link with code.".into()),
                Block::Heading(2, "Section".into()),
                Block::Item("An item that wraps.".into()),
                Block::Item("Another".into()),
                Block::Row(vec!["one".into(), "two".into()]),
                Block::Row(vec!["three".into(), "four".into()]),
            ]
        );
    }

    /// The credits built into the program hold every section and every
    /// photograph of CREDITS.md, with no Markdown left showing.
    #[test]
    fn every_credit_is_built_in() {
        let blocks = blocks();
        let headings: Vec<&str> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading(_, t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        for wanted in ["Rust crates", "Fonts", "Data", "Photographs", "Music"] {
            assert!(headings.contains(&wanted), "{wanted} in {headings:?}");
        }
        let photos = blocks.iter().filter(|b| matches!(b, Block::Row(cells) if cells.len() == 3)).count();
        assert!(photos >= 31, "{photos} rows of three cells");
        for block in blocks {
            let text = match block {
                Block::Heading(_, t) | Block::Paragraph(t) | Block::Item(t) => t.clone(),
                Block::Row(cells) => cells.join(" "),
            };
            assert!(!text.contains("](") && !text.contains("**") && !text.contains('`'), "{text}");
        }
        assert!(blocks.iter().any(|b| matches!(b, Block::Paragraph(t) if t.contains("Pan-STARRS1"))));
    }
}
