//! What the pane draws over one block's own text: the marks that give it its shape, and the
//! markers it keeps out of the way. A block is stored as blocks, so its kind comes from the block
//! itself, not from a mark a line happens to carry.

mod draw;
mod inline;
mod marks;
mod parse;
mod read;
#[cfg(test)]
mod tests;

pub use draw::*;
pub use marks::*;
pub use parse::*;
pub use read::*;

use parse::{heading, is_fence, list_mark, quote_mark};

/// The kind of one block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Block {
    #[default]
    Text,
    Heading(usize),
    Bullet,
    Numbered,
    Quote,
    Code,
    Table,
    Image,
    Video,
}

/// The kinds the menus offer, in order. Headings stop at four, as Notion's do: a deeper heading
/// reads smaller than the words around it and is no block a person picks.
pub const BLOCKS: [Block; 9] = [
    Block::Text,
    Block::Heading(1),
    Block::Heading(2),
    Block::Heading(3),
    Block::Heading(4),
    Block::Bullet,
    Block::Numbered,
    Block::Quote,
    Block::Code,
];

impl Block {
    /// The kind's name in the room, which both sides read.
    pub fn name(self) -> &'static str {
        match self {
            Block::Text => "text",
            Block::Heading(1) => "heading1",
            Block::Heading(2) => "heading2",
            Block::Heading(3) => "heading3",
            Block::Heading(4) => "heading4",
            Block::Heading(5) => "heading5",
            Block::Heading(_) => "heading6",
            Block::Bullet => "bullet",
            Block::Numbered => "numbered",
            Block::Quote => "quote",
            Block::Code => "code",
            Block::Table => "table",
            Block::Image => "image",
            Block::Video => "video",
        }
    }

    /// The kind a room name stands for, or none for a kind this build does not draw.
    pub fn from_name(name: &str) -> Option<Block> {
        Some(match name {
            "text" => Block::Text,
            "heading1" => Block::Heading(1),
            "heading2" => Block::Heading(2),
            "heading3" => Block::Heading(3),
            "heading4" => Block::Heading(4),
            "heading5" => Block::Heading(5),
            "heading6" => Block::Heading(6),
            "bullet" => Block::Bullet,
            "numbered" => Block::Numbered,
            "quote" => Block::Quote,
            "code" => Block::Code,
            "table" => Block::Table,
            "image" => Block::Image,
            "video" => Block::Video,
            _ => return None,
        })
    }

    /// The markdown a line of this block opens with, for the text a model reads.
    pub fn marker(self) -> String {
        match self {
            Block::Text | Block::Table | Block::Image | Block::Video => String::new(),
            Block::Heading(level) => format!("{} ", "#".repeat(level.clamp(1, 6))),
            Block::Bullet => "- ".to_string(),
            Block::Numbered => "1. ".to_string(),
            Block::Quote => "> ".to_string(),
            Block::Code => "```".to_string(),
        }
    }

    /// The block a line of plain markdown belongs to, used when a document written as text is
    /// read and when a mark is typed on a block with no words.
    pub fn of_line(line: &str) -> Block {
        if let Some((hashes, _, _)) = heading(line) {
            return Block::Heading(hashes);
        }

        if quote_mark(line).is_some() {
            return Block::Quote;
        }

        if line.starts_with('|') {
            return Block::Table;
        }

        match list_mark(line) {
            Some(len) if line[..len].starts_with(|c: char| c.is_ascii_digit()) => Block::Numbered,
            Some(_) => Block::Bullet,
            None if is_fence(line) => Block::Code,
            None => Block::Text,
        }
    }

    /// The kind's name in an element key: `heading-2`, `bullet`, and so on.
    pub fn key(self) -> String {
        match self {
            Block::Text => "text".to_string(),
            Block::Heading(level) => format!("heading-{level}"),
            Block::Bullet => "bullet".to_string(),
            Block::Numbered => "numbered".to_string(),
            Block::Quote => "quote".to_string(),
            Block::Code => "code".to_string(),
            Block::Table => "table".to_string(),
            Block::Image => "image".to_string(),
            Block::Video => "video".to_string(),
        }
    }
}
