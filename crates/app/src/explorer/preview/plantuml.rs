// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! A deliberately small, offline sequence-diagram subset of PlantUML. Never runs PlantUML,
//! evaluates directives, reads includes, fetches URLs, or embeds user-provided SVG. A file
//! outside the supported grammar is displayed as highlighted source instead.

use std::fmt::Write as _;

const MAX_SOURCE: usize = 64 * 1024;
const MAX_PARTICIPANTS: usize = 6;
const MAX_MESSAGES: usize = 24;
const MAX_LABEL: usize = 42;
const MAX_CANVAS: usize = 2_048;

#[derive(Debug)]
struct Participant<'a> {
    id: &'a str,
    label: &'a str,
}

#[derive(Debug)]
struct Message<'a> {
    from: usize,
    to: usize,
    dashed: bool,
    label: &'a str,
}

#[derive(Debug, Default)]
struct Sequence<'a> {
    title: Option<&'a str>,
    people: Vec<Participant<'a>>,
    messages: Vec<Message<'a>>,
}

fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// Reject features with visual semantics that the basic preview cannot represent, rather than
// silently rendering a misleading diagram. Plain Unicode text is escaped for generated SVG.
fn plain(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= MAX_LABEL
        && !s.chars().any(char::is_control)
        && !s.contains([
            '\\', '\u{202a}', '\u{202b}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}',
            '\u{2068}', '\u{2069}',
        ])
        && ![
            "[[", "]]", "**", "//", "__", "<b>", "<i>", "<color", "<img", "<size", "<font",
        ]
        .iter()
        .any(|tag| s.contains(tag))
}

impl<'a> Sequence<'a> {
    fn person(&mut self, id: &'a str, label: &'a str) -> Option<usize> {
        if !identifier(id) || !plain(label) {
            return None;
        }
        if let Some(index) = self.people.iter().position(|p| p.id == id) {
            return Some(index);
        }
        if self.people.len() == MAX_PARTICIPANTS {
            return None;
        }
        self.people.push(Participant { id, label });
        Some(self.people.len() - 1)
    }
}

fn declaration(text: &str) -> Option<(&str, &str)> {
    if let Some(quoted) = text.strip_prefix('"') {
        let (label, rest) = quoted.split_once('"')?;
        let id = rest.trim().strip_prefix("as ")?;
        Some((id.trim(), label))
    } else if let Some((label, id)) = text.split_once(" as ") {
        identifier(label.trim()).then_some((id.trim(), label.trim()))
    } else {
        Some((text, text))
    }
}

fn message(line: &str) -> Option<(&str, &str, bool, bool, &str)> {
    let (ends, label) = line.split_once(':')?;
    let label = label.trim();
    if !plain(label) {
        return None;
    }
    for (arrow, reverse, dashed) in [
        ("-->", false, true),
        ("<--", true, true),
        ("->", false, false),
        ("<-", true, false),
    ] {
        if let Some((left, right)) = ends.split_once(arrow) {
            let (left, right) = (left.trim(), right.trim());
            if !identifier(left) || !identifier(right) || left == right {
                return None;
            }
            return Some((left, right, reverse, dashed, label));
        }
    }
    None
}

fn parse(source: &str) -> Option<Sequence<'_>> {
    if source.len() > MAX_SOURCE {
        return None;
    }
    let mut sequence = Sequence::default();
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('\''));
    if lines.next()? != "@startuml" {
        return None;
    }
    while let Some(line) = lines.next() {
        if line == "@enduml" {
            return (lines.next().is_none() && !sequence.messages.is_empty()).then_some(sequence);
        }
        if let Some(label) = line.strip_prefix("title ") {
            if !plain(label)
                || sequence.title.replace(label).is_some()
                || !sequence.messages.is_empty()
            {
                return None;
            }
        } else if let Some(rest) = line.strip_prefix("participant ") {
            if !sequence.messages.is_empty() {
                return None;
            }
            let (id, label) = declaration(rest.trim())?;
            if sequence.people.iter().any(|p| p.id == id) {
                return None;
            }
            sequence.person(id, label)?;
        } else {
            if sequence.messages.len() == MAX_MESSAGES {
                return None;
            }
            let (left, right, reverse, dashed, label) = message(line)?;
            // Implicit participants appear in textual left-to-right order, even when the first
            // message points left. Keep that order and reverse just the sender/recipient.
            let left = sequence.person(left, left)?;
            let right = sequence.person(right, right)?;
            let (from, to) = if reverse {
                (right, left)
            } else {
                (left, right)
            };
            sequence.messages.push(Message {
                from,
                to,
                dashed,
                label,
            });
        }
    }
    None
}

// All markup is generated from these fixed templates; user text is XML-escaped.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn row_text(svg: &mut String, x: usize, y: usize, label: &str, size: usize, fill: &str) {
    let label = escaped(label);
    let _ = write!(
        svg,
        r#"<text x="{x}" y="{y}" font-size="{size}" fill="{fill}" text-anchor="middle">{label}</text>"#
    );
}

fn participant_box(svg: &mut String, x: usize, top: usize, width: usize, label: &str) {
    let left = x - width / 2;
    let _ = write!(
        svg,
        r##"<rect x="{left}" y="{top}" width="{width}" height="40" rx="8" fill="#f1f5f9" stroke="#64748b"/>"##
    );
    row_text(svg, x, top + 25, label, 16, "#1e293b");
}

pub(super) struct DiagramSvg {
    pub(super) bytes: Vec<u8>,
    pub(super) width: u32,
    pub(super) height: u32,
}

/// Generate a self-contained SVG for the supported sequence grammar. None means show source.
/// All dimensions and entity counts are bounded, including the SVG rasterization request.
pub(super) fn sequence_svg(source: &str) -> Option<DiagramSvg> {
    let seq = parse(source)?;
    // A deliberately generous estimate for CJK labels as well as Latin. If a diagram would be
    // too wide with readable text, use source instead rather than shrinking it to illegibility.
    let name_width = seq
        .people
        .iter()
        .map(|p| p.label.chars().count())
        .max()?
        .max(3)
        * 16
        + 24;
    let message_gap = seq
        .messages
        .iter()
        .map(|m| {
            let span = m.from.abs_diff(m.to);
            (m.label.chars().count() * 14 + 24).div_ceil(span)
        })
        .max()?;
    let step = (name_width + 32).max(message_gap).max(160);
    let layout_width = 64 + step * seq.people.len();
    let width = layout_width.max(seq.title.map_or(0, |title| title.chars().count() * 20 + 64));
    let top = if seq.title.is_some() { 60 } else { 24 };
    let bottom = top + 58 + seq.messages.len() * 42;
    let height = bottom + 64;
    if width > MAX_CANVAS || height > MAX_CANVAS {
        return None;
    }
    let x = |index: usize| (width - layout_width) / 2 + 32 + step / 2 + index * step;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="100%" height="100%" fill="white"/><g font-family="Arial, sans-serif">"#
    );
    if let Some(title) = seq.title {
        row_text(&mut svg, width / 2, 37, title, 20, "#1e293b");
    }
    for (i, person) in seq.people.iter().enumerate() {
        let x = x(i);
        let first = top + 40;
        let _ = write!(
            svg,
            r##"<line x1="{x}" y1="{first}" x2="{x}" y2="{bottom}" stroke="#94a3b8" stroke-dasharray="5 5"/>"##
        );
        participant_box(&mut svg, x, top, name_width, person.label);
        participant_box(&mut svg, x, bottom, name_width, person.label);
    }
    for (i, message) in seq.messages.iter().enumerate() {
        let (from, to) = (x(message.from), x(message.to));
        let y = top + 80 + i * 42;
        let dash = if message.dashed {
            r#" stroke-dasharray="5 4""#
        } else {
            ""
        };
        let _ = write!(
            svg,
            r##"<line x1="{from}" y1="{y}" x2="{to}" y2="{y}" stroke="#334155" stroke-width="1.5"{dash}/>"##
        );
        let arrow_base = if to > from { to - 9 } else { to + 9 };
        let _ = write!(
            svg,
            r##"<path d="M {to} {y} L {arrow_base} {} L {arrow_base} {} Z" fill="#334155"/>"##,
            y - 5,
            y + 5
        );
        row_text(
            &mut svg,
            (from + to) / 2,
            y - 9,
            message.label,
            14,
            "#1e293b",
        );
    }
    svg.push_str("</g></svg>");
    Some(DiagramSvg {
        bytes: svg.into_bytes(),
        width: u32::try_from(width).ok()?,
        height: u32::try_from(height).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_draws_a_basic_sequence_with_aliases_and_return_arrows() {
        let body = "@startuml\n title Demo\nparticipant \"Gateway API\" as A\nparticipant B\nA -> B: request\nA <-- B: result\n@enduml";
        let sequence = parse(body).expect("sequence");
        assert_eq!(sequence.people[0].label, "Gateway API");
        assert_eq!((sequence.messages[1].from, sequence.messages[1].to), (1, 0));
        assert!(sequence.messages[1].dashed);
        let picture = String::from_utf8(sequence_svg(body).expect("picture").bytes).expect("SVG");
        assert!(picture.contains("Gateway API"));
        assert!(picture.contains("stroke-dasharray=\"5 4\""));
        assert!(picture.contains(">request</text>"));
    }

    #[test]
    fn a_first_leftward_arrow_preserves_implicit_participant_order() {
        let seq = parse("@startuml\nLeft <- Right: hi\n@enduml").expect("sequence");
        assert_eq!(seq.people[0].id, "Left");
        assert_eq!(seq.people[1].id, "Right");
        assert_eq!((seq.messages[0].from, seq.messages[0].to), (1, 0));
    }

    #[test]
    fn implicit_participants_and_xml_special_characters_are_supported() {
        let body = "@startuml\nA->B: a & < 2\n@enduml";
        let picture = String::from_utf8(sequence_svg(body).expect("picture").bytes).expect("SVG");
        assert!(picture.contains(">a &amp; &lt; 2</text>"));
        assert!(!picture.contains("<image"));
        assert!(!picture.contains("href="));
    }

    #[test]
    fn unsupported_or_incomplete_diagrams_fall_back_as_a_whole() {
        for body in [
            "@startuml\n!include https://example.invalid/a.puml\nA -> B: hi\n@enduml",
            "@startuml\nclass Foo\nclass Bar\nFoo -> Bar: hi\n@enduml",
            "@startuml\nA -> B: hi",
            "@startuml\nA -> B: hi\n@enduml\n@startuml\nB -> A: bye\n@enduml",
            "@startuml\nA -> B: hi\nalt condition\nB -> A: bye\nend\n@enduml",
            "@startuml\nA -> A: self\n@enduml",
            "@startuml\nA -> B: hi\nparticipant A\n@enduml",
            "@startuml\nparticipant A\nparticipant \"Duplicate\" as A\nA -> B: hi\n@enduml",
            "@startuml\nA -> B: <img:http://example.invalid/a.png>\n@enduml",
            "@startuml\nA -> B: message\\nwith escape\n@enduml",
        ] {
            assert!(sequence_svg(body).is_none(), "{body}");
        }
    }

    #[test]
    fn diagram_work_is_bounded() {
        let many = format!(
            "@startuml\n{}@enduml",
            "A -> B: hi\n".repeat(MAX_MESSAGES + 1)
        );
        assert!(sequence_svg(&many).is_none());
        let large = format!(
            "@startuml\n' {}\nA -> B: hi\n@enduml",
            "x".repeat(MAX_SOURCE)
        );
        assert!(sequence_svg(&large).is_none());
        let long = format!("@startuml\nA -> B: {}\n@enduml", "x".repeat(MAX_LABEL + 1));
        assert!(sequence_svg(&long).is_none());
        let people = format!(
            "@startuml\n{}A -> B: hi\n@enduml",
            (0..MAX_PARTICIPANTS + 1)
                .map(|i| format!("participant P{i}\n"))
                .collect::<String>()
        );
        assert!(sequence_svg(&people).is_none());
    }
}
