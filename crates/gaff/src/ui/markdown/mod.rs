//! What the pane draws over one block's own text: the marks that give it its shape, and the
//! markers it keeps out of the way. A block is stored as blocks, so its kind comes from the block
//! itself, not from a mark a line happens to carry.

mod draw;
mod inline;
mod marks;
mod parse;
mod paste;
mod read;
pub mod table;
#[cfg(test)]
mod tests;
mod write;

pub use draw::*;
pub use marks::*;
pub use parse::*;
pub use paste::{PastedBlock, pasted_blocks};
pub use read::*;
pub use table::{Table, parse_layout};
pub use write::{BlockText, blank, block_markdown, join_markdown, slice_markdown};

use parse::prefix;

/// The kind of one block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Block {
    #[default]
    Text,
    Heading(usize),
    Bullet,
    Numbered,
    Task(bool),
    Quote,
    Code,
    Table,
    Image,
    Video,
    Divider,
}

/// The kinds the menus offer, in order. Headings stop at four, as Notion's do: a deeper heading
/// reads smaller than the words around it and is no block a person picks.
pub const BLOCKS: [Block; 13] = [
    Block::Text,
    Block::Heading(1),
    Block::Heading(2),
    Block::Heading(3),
    Block::Heading(4),
    Block::Bullet,
    Block::Numbered,
    Block::Task(false),
    Block::Quote,
    Block::Code,
    Block::Table,
    Block::Image,
    Block::Divider,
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
            Block::Task(true) => "taskChecked",
            Block::Task(false) => "task",
            Block::Quote => "quote",
            Block::Code => "code",
            Block::Table => "table",
            Block::Image => "image",
            Block::Video => "video",
            Block::Divider => "divider",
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
            "task" => Block::Task(false),
            "taskChecked" => Block::Task(true),
            "quote" => Block::Quote,
            "code" => Block::Code,
            "table" => Block::Table,
            "image" => Block::Image,
            "video" => Block::Video,
            "divider" => Block::Divider,
            _ => return None,
        })
    }

    /// The block a line's typed mark stands for, or Text when the line opens with no mark.
    pub fn of_line(line: &str) -> Block {
        prefix(line).map_or(Block::Text, |(kind, _)| kind)
    }

    /// Whether the block draws a field a person can type in.
    pub fn has_field(self) -> bool {
        !matches!(self, Block::Divider | Block::Image | Block::Video)
    }

    /// Whether the block is a list item, which nests and carries a mark.
    pub fn is_list(self) -> bool {
        matches!(self, Block::Bullet | Block::Numbered | Block::Task(_))
    }

    /// Which list family a kind belongs to; checked and unchecked tasks are one family.
    pub fn list_family(self) -> Option<u8> {
        match self {
            Block::Bullet => Some(0),
            Block::Numbered => Some(1),
            Block::Task(_) => Some(2),
            _ => None,
        }
    }

    /// Whether two kinds name the same list family, with task check state ignored.
    pub fn same_kind(self, other: Block) -> bool {
        match (self, other) {
            (Block::Task(_), Block::Task(_)) => true,
            _ => self == other,
        }
    }

    /// The kind a menu and the selection highlight compare against: a task is always the
    /// unchecked menu entry, so a checked item still marks the row in force.
    pub fn menu_kind(self) -> Block {
        match self {
            Block::Task(_) => Block::Task(false),
            other => other,
        }
    }
}
