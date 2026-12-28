use std::ops::Range;

use super::Block;

pub struct BlockText<'a> {
    pub kind: Block,
    pub text: &'a str,
    pub depth: u8,
    pub numbered: usize,
    pub code_language: Option<&'a str>,
    pub title: Option<&'a str>,
    pub alt: Option<&'a str>,
}

pub fn blank(block: &BlockText<'_>) -> bool {
    let code_with_meta = block.kind == Block::Code
        && (block.code_language.is_some_and(|value| !value.is_empty())
            || block.title.is_some_and(|value| !value.trim().is_empty()));

    block.text.trim().is_empty()
        && !matches!(block.kind, Block::Image | Block::Video | Block::Divider)
        && !code_with_meta
}

pub fn block_markdown(block: &BlockText<'_>) -> String {
    if blank(block) {
        return String::new();
    }

    let text = block.text;
    let indent = "  ".repeat((block.depth as usize).min(8));

    match block.kind {
        Block::Heading(level) => format!("{} {}", "#".repeat(level.min(6)), text),
        Block::Bullet => first_line(&indent, "- ", text),
        Block::Numbered => first_line(&indent, &format!("{}. ", block.numbered), text),
        Block::Task(checked) => {
            let mark = match checked {
                true => "- [x] ",
                false => "- [ ] ",
            };

            first_line(&indent, mark, text)
        }
        Block::Quote => text
            .split('\n')
            .map(|line| match line.is_empty() {
                true => ">".to_string(),
                false => format!("> {line}"),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Block::Code => {
            let title = block.title.unwrap_or("").trim();
            let language = match block.code_language {
                Some(value) => value,
                None if title.is_empty() => "",
                None => "text",
            };
            let info = [language, title]
                .into_iter()
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let fence = format!("```{info}");

            match text.is_empty() {
                true => format!("{fence}\n```"),
                false => format!("{fence}\n{text}\n```"),
            }
        }
        Block::Image => format!("![{}]({})", block.alt.unwrap_or(""), text),
        Block::Divider => "---".to_string(),
        _ => text.to_string(),
    }
}

fn first_line(indent: &str, mark: &str, text: &str) -> String {
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or("");
    let mut out = format!("{indent}{mark}{first}");

    for line in lines {
        out.push('\n');
        out.push_str(line);
    }

    out
}

pub fn join_markdown(pieces: &[(usize, Block, String)]) -> String {
    let kept: Vec<&(usize, Block, String)> = pieces
        .iter()
        .filter(|(_, _, markdown)| !markdown.is_empty())
        .collect();
    let mut out = String::new();

    for (at, (index, kind, markdown)) in kept.iter().enumerate() {
        if at > 0 {
            let (previous, previous_kind, _) = kept[at - 1];
            let empties = index.saturating_sub(previous + 1);
            let list = empties == 0 && previous_kind.is_list() && kind.is_list();

            out.push_str(match list {
                true => "\n",
                false => "\n\n",
            });

            for _ in 0..empties {
                out.push('\n');
            }
        }

        out.push_str(markdown);
    }

    out
}

// A partial copy keeps the marks whose delimiters both fall in the slice, and drops delimiters
// that straddle its edge so the pasted markdown stays balanced.
pub fn slice_markdown(
    text: &str,
    delimiters: &[(Range<usize>, bool)],
    from: usize,
    to: usize,
) -> String {
    let from = from.min(text.len());
    let to = to.min(text.len()).max(from);
    let mut ranges: Vec<(&Range<usize>, bool)> = delimiters
        .iter()
        .filter(|(range, _)| range.start >= from && range.end <= to)
        .map(|(range, open)| (range, *open))
        .collect();

    ranges.sort_by_key(|(range, _)| range.start);

    let mut keep = vec![false; ranges.len()];
    let mut stack: Vec<usize> = Vec::new();

    for (index, (_, open)) in ranges.iter().enumerate() {
        if *open {
            stack.push(index);
        } else if let Some(open) = stack.pop() {
            keep[open] = true;
            keep[index] = true;
        }
    }

    if keep.iter().all(|keep| *keep) {
        return text[from..to].to_string();
    }

    let mut out = String::new();
    let mut at = from;

    for ((range, _), keep) in ranges.iter().zip(keep) {
        if keep {
            continue;
        }

        let start = range.start.max(at);

        if at < start {
            out.push_str(&text[at..start]);
        }

        at = at.max(range.end);
    }

    if at < to {
        out.push_str(&text[at..to]);
    }

    out
}
