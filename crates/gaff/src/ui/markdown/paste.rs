use super::parse::{heading, prefix, quote_mark};
use super::table::parse_separator;
use super::{Block, Table};

/// One block a paste brings, as the markdown line that names it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastedBlock {
    pub kind: Block,
    pub text: String,
    pub depth: u8,
    pub code_language: Option<String>,
    pub title: Option<String>,
    pub alt: Option<String>,
}

impl PastedBlock {
    pub fn plain(kind: Block, text: String) -> Self {
        Self {
            kind,
            text,
            depth: 0,
            code_language: None,
            title: None,
            alt: None,
        }
    }
}

/// The blocks pasted markdown names: one per line, with fences, tables and quotes taking the
/// lines they span. A blank line adds no block.
pub fn pasted_blocks(markdown: &str) -> Vec<PastedBlock> {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut out = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut at = 0;

    while at < lines.len() {
        let line = lines[at];

        if line.trim().is_empty() {
            at += 1;

            continue;
        }

        if let Some(info) = line.strip_prefix("```") {
            let (code_language, title) = fence_info(info);
            let mut body: Vec<&str> = Vec::new();

            at += 1;

            while at < lines.len() && !lines[at].starts_with("```") {
                body.push(lines[at]);
                at += 1;
            }

            at += 1;
            stack.clear();
            out.push(PastedBlock {
                kind: Block::Code,
                text: body.join("\n"),
                depth: 0,
                code_language,
                title,
                alt: None,
            });

            continue;
        }

        if let Some((level, words)) = heading_line(line) {
            stack.clear();
            out.push(PastedBlock::plain(Block::Heading(level), words.to_string()));
            at += 1;

            continue;
        }

        if let Some((alt, url)) = image_line(line) {
            stack.clear();
            out.push(PastedBlock {
                kind: Block::Image,
                text: url.to_string(),
                depth: 0,
                code_language: None,
                title: None,
                alt: Some(alt.to_string()),
            });
            at += 1;

            continue;
        }

        if table_start(&lines, at) {
            let mut end = at + 2;

            while end < lines.len() && looks_table_row(lines[end]) {
                end += 1;
            }

            let raw = lines[at..end].join("\n");

            stack.clear();
            out.push(PastedBlock::plain(
                Block::Table,
                Table::parse(&raw).serialize(),
            ));
            at = end;

            continue;
        }

        if line.trim() == "---" {
            stack.clear();
            out.push(PastedBlock::plain(Block::Divider, String::new()));
            at += 1;

            continue;
        }

        if quote_mark(line).is_some() {
            let mut body: Vec<String> = Vec::new();

            while at < lines.len() {
                let Some(mark) = quote_mark(lines[at]) else {
                    break;
                };

                body.push(lines[at][mark..].to_string());
                at += 1;
            }

            stack.clear();
            out.push(PastedBlock::plain(Block::Quote, body.join("\n")));

            continue;
        }

        if let Some((kind, words)) = list_line(line) {
            let depth = list_depth(&mut stack, line);

            out.push(PastedBlock {
                depth,
                ..PastedBlock::plain(kind, words.to_string())
            });
            at += 1;

            continue;
        }

        stack.clear();
        out.push(PastedBlock::plain(Block::Text, line.to_string()));
        at += 1;
    }

    out
}

// The code language and title a fence line names, with the plain spellings dropped.
fn fence_info(info: &str) -> (Option<String>, Option<String>) {
    let info = info.trim();

    if info.is_empty() {
        return (None, None);
    }

    let (word, rest) = match info.find(char::is_whitespace) {
        Some(at) => (&info[..at], info[at..].trim()),
        None => (info, ""),
    };
    let plain = crate::code_language::find(word).is_some_and(|entry| entry.token.is_empty());
    let language = (!word.is_empty() && !plain).then(|| word.to_string());
    let title = (!rest.is_empty()).then(|| rest.to_string());

    (language, title)
}

// A heading's level and words, or none when the line carries no heading mark.
fn heading_line(line: &str) -> Option<(usize, &str)> {
    if let Some((level, _, words)) = heading(line) {
        return Some((level, words.trim_end()));
    }

    let hashes = line.chars().take_while(|c| *c == '#').count();

    (hashes > 0 && hashes <= 6 && hashes == line.len()).then_some((hashes, ""))
}

// The alt words and address an image line names, or none when the line is no image.
fn image_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim().strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let url = rest.strip_suffix(')')?;

    if alt.contains(']') || url.is_empty() || url.contains(char::is_whitespace) {
        return None;
    }

    Some((alt, url))
}

fn looks_table_row(line: &str) -> bool {
    let line = line.trim();

    !line.is_empty() && line.contains('|')
}

fn table_start(lines: &[&str], at: usize) -> bool {
    looks_table_row(lines[at])
        && lines
            .get(at + 1)
            .is_some_and(|next| parse_separator(next).is_some())
}

// The list kind a line's mark names and the words after it, or none for another kind.
fn list_line(line: &str) -> Option<(Block, &str)> {
    let trimmed = line.trim_start();

    if let Some((checked, len)) = task_line(trimmed) {
        return Some((Block::Task(checked), &trimmed[len..]));
    }

    let (kind, len) = prefix(trimmed)?;

    kind.is_list().then(|| (kind, &trimmed[len..]))
}

// A task line's checked state and the bytes its mark takes, with no words allowed after the box.
fn task_line(line: &str) -> Option<(bool, usize)> {
    for marker in ["- ", "* ", "+ "] {
        let Some(rest) = line.strip_prefix(marker) else {
            continue;
        };

        for (mark, checked) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
            let Some(tail) = rest.strip_prefix(mark) else {
                continue;
            };

            if tail.is_empty() || tail.starts_with(' ') {
                let space = usize::from(!tail.is_empty());

                return Some((checked, marker.len() + mark.len() + space));
            }
        }
    }

    None
}

// The width a line steps in by, one tab counting as two spaces.
fn list_indent(line: &str) -> usize {
    let mut width = 0;

    for ch in line.chars() {
        match ch {
            ' ' => width += 1,
            '\t' => width += 2,
            _ => break,
        }
    }

    width
}

// One indent step nests one level deeper, and a shallower indent returns to the level it matches.
fn list_depth(stack: &mut Vec<usize>, line: &str) -> u8 {
    let indent = list_indent(line);

    if stack.is_empty() {
        stack.push(indent);

        return 0;
    }

    if indent < stack[0] {
        stack[0] = indent;
    }

    while stack.len() > 1 && indent < stack[stack.len() - 1] {
        stack.pop();
    }

    if indent > stack[stack.len() - 1] {
        stack.push(indent);
    }

    (stack.len() - 1).min(8) as u8
}
