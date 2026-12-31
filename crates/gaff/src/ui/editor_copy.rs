use std::ops::Range;

use rune::{ClipboardContent, SelectedText, TextSelection};

use crate::screen::{Chosen, LiveBlock, Screen};
use crate::theme;
use crate::ui::editor_lists;
use crate::ui::markdown::{self, Block, BlockRead, BlockText};

#[derive(Clone)]
pub(super) struct CopyBlock {
    id: String,
    kind: Block,
    text: String,
    depth: u8,
    numbered: usize,
    code_language: Option<String>,
    title: Option<String>,
    alt: Option<String>,
}

impl CopyBlock {
    fn block_text(&self) -> BlockText<'_> {
        BlockText {
            kind: self.kind,
            text: &self.text,
            depth: self.depth,
            numbered: self.numbered,
            code_language: self.code_language.as_deref(),
            title: self.title.as_deref(),
            alt: self.alt.as_deref(),
        }
    }

    fn markdown(&self) -> String {
        markdown::block_markdown(&self.block_text())
    }

    fn content(&self) -> bool {
        !markdown::blank(&self.block_text())
    }

    fn read(&self) -> BlockRead {
        markdown::block_read_code_language(
            self.kind,
            &self.text,
            &theme::kit(true),
            self.code_language.as_deref(),
        )
    }

    fn slice(&self, range: Range<usize>) -> String {
        let read = self.read();
        let from = read.raw_at(&self.text, range.start).min(self.text.len());
        let to = read
            .raw_end(&self.text, range.end)
            .min(self.text.len())
            .max(from);

        markdown::slice_markdown(&self.text, read.delimiters(), from, to)
    }
}

fn live_block_text(block: &LiveBlock, numbered: usize) -> BlockText<'_> {
    BlockText {
        kind: block.kind,
        text: &block.edit.text,
        depth: block.depth,
        numbered,
        code_language: block.code_language.as_deref(),
        title: block.title.as_deref(),
        alt: block.alt.as_deref(),
    }
}

fn live_read(block: &LiveBlock) -> BlockRead {
    markdown::block_read_code_language(
        block.kind,
        &block.edit.text,
        &theme::kit(true),
        block.code_language.as_deref(),
    )
}

fn visible_span(read: &BlockRead, text: &str) -> (usize, usize) {
    (read.raw_at(text, 0), read.raw_end(text, read.shown.len()))
}

pub(super) fn snapshot(blocks: &[LiveBlock]) -> Vec<CopyBlock> {
    let numbers = editor_lists::numbers(blocks);

    blocks
        .iter()
        .zip(numbers)
        .map(|(block, numbered)| CopyBlock {
            id: block.id.clone(),
            kind: block.kind,
            text: block.edit.text.clone(),
            depth: block.depth,
            numbered,
            code_language: block.code_language.clone(),
            title: block.title.clone(),
            alt: block.alt.clone(),
        })
        .collect()
}

pub(super) fn copy_source(
    blocks: Vec<CopyBlock>,
) -> impl Fn(&TextSelection) -> Option<String> + 'static {
    move |selection| selection_markdown(&blocks, selection)
}

pub(super) fn selection_markdown_for(
    blocks: &[LiveBlock],
    selection: &TextSelection,
) -> Option<String> {
    selection_markdown(&snapshot(blocks), selection)
}

fn selection_markdown(blocks: &[CopyBlock], selection: &TextSelection) -> Option<String> {
    let texts = selection.texts();
    let mut pieces: Vec<(usize, Block, String)> = Vec::new();
    let mut selected: Vec<usize> = Vec::new();
    let mut all_whole = true;

    for (index, block) in blocks.iter().enumerate() {
        if block.kind == Block::Divider {
            continue;
        }

        let content = block.content();

        if block.kind == Block::Table {
            let cells: Vec<(usize, usize, &SelectedText)> = texts
                .iter()
                .filter(|text| text.is_selected())
                .filter_map(|text| {
                    let (id, row, col) = crate::screen::tables::parse_cell_read_key(text.key()?)?;

                    (id == block.id).then_some((row, col, text))
                })
                .collect();

            if cells.is_empty() {
                if content {
                    all_whole = false;
                }

                continue;
            }

            let layout = markdown::parse_layout(&block.text);
            let total = layout.table.rows.len().max(1) * layout.table.columns();
            let whole = cells.len() == total && cells.iter().all(|(_, _, text)| text.is_whole());

            selected.push(index);

            if content && !whole {
                all_whole = false;
            }

            pieces.push((
                index,
                block.kind,
                super::editor_table::table_copy(&block.text, &cells),
            ));
            continue;
        }

        let selected_text = texts.iter().find(|text| {
            text.is_selected()
                && text.key().and_then(|key| key.strip_prefix("read-")) == Some(block.id.as_str())
        });

        let Some(text) = selected_text else {
            if content {
                all_whole = false;
            }

            continue;
        };

        selected.push(index);

        if content && !text.is_whole() {
            all_whole = false;
        }

        let markdown = match text.is_whole() {
            true => block.markdown(),
            false => block.slice(text.range()),
        };

        pieces.push((index, block.kind, markdown));
    }

    let whole_page = !selected.is_empty() && all_whole;

    if let (Some(first), Some(last)) = (
        selected.iter().min().copied(),
        selected.iter().max().copied(),
    ) {
        for (index, block) in blocks.iter().enumerate() {
            if block.kind == Block::Divider && (whole_page || (index >= first && index <= last)) {
                pieces.push((index, block.kind, block.markdown()));
            }
        }
    }

    pieces.sort_by_key(|(index, ..)| *index);

    let out = markdown::join_markdown(&pieces);

    (!out.is_empty()).then_some(out)
}

pub(crate) fn chosen_markdown(blocks: &[LiveBlock], chosen: &[Chosen]) -> String {
    let numbers = editor_lists::numbers(blocks);
    let mut pieces: Vec<(usize, Block, String)> = Vec::new();
    let mut selected: Vec<usize> = Vec::new();
    let mut all_whole = true;

    for (index, block) in blocks.iter().enumerate() {
        if block.kind == Block::Divider {
            continue;
        }

        let text = live_block_text(block, numbers[index]);
        let content = !markdown::blank(&text);

        if block.kind == Block::Table {
            let cells: Vec<&Chosen> = chosen
                .iter()
                .filter(|piece| piece.block == block.id)
                .collect();

            if cells.is_empty() {
                if content {
                    all_whole = false;
                }

                continue;
            }

            let (markdown, whole) = table_copy_chosen(&block.edit.text, &cells);

            selected.push(index);

            if content && !whole {
                all_whole = false;
            }

            pieces.push((index, block.kind, markdown));
            continue;
        }

        let Some(piece) = chosen.iter().find(|piece| piece.block == block.id) else {
            if content {
                all_whole = false;
            }

            continue;
        };

        selected.push(index);

        let read = live_read(block);
        let (from, to) = visible_span(&read, &block.edit.text);
        let whole = from < to && piece.from <= from && piece.to >= to;

        if content && !whole {
            all_whole = false;
        }

        let markdown = match whole {
            true => markdown::block_markdown(&text),
            false => {
                markdown::slice_markdown(&block.edit.text, read.delimiters(), piece.from, piece.to)
            }
        };

        pieces.push((index, block.kind, markdown));
    }

    let whole_page = !selected.is_empty() && all_whole;

    if let (Some(first), Some(last)) = (
        selected.iter().min().copied(),
        selected.iter().max().copied(),
    ) {
        for (index, block) in blocks.iter().enumerate() {
            if block.kind == Block::Divider && (whole_page || (index >= first && index <= last)) {
                pieces.push((
                    index,
                    block.kind,
                    markdown::block_markdown(&live_block_text(block, 0)),
                ));
            }
        }
    }

    pieces.sort_by_key(|(index, ..)| *index);

    markdown::join_markdown(&pieces)
}

fn table_copy_chosen(block_text: &str, pieces: &[&Chosen]) -> (String, bool) {
    let layout = markdown::parse_layout(block_text);
    let table = &layout.table;
    let cols = table.columns();
    let rows = table.rows.len().max(1);
    let mut cells: Vec<(usize, usize, String, bool)> = Vec::new();

    for piece in pieces {
        let mut found = false;

        for row in 0..table.rows.len() {
            for col in 0..cols {
                let Some(range) = layout.cell_range(row, col) else {
                    continue;
                };

                if piece.from >= range.start && piece.to <= range.end {
                    let whole = piece.from <= range.start && piece.to >= range.end;
                    let slice = block_text
                        .get(piece.from..piece.to)
                        .unwrap_or("")
                        .to_string();

                    cells.push((row, col, slice, whole));
                    found = true;
                    break;
                }
            }

            if found {
                break;
            }
        }
    }

    if cells.is_empty() {
        return (String::new(), false);
    }

    let total = rows * cols;
    let whole = cells.len() == total && cells.iter().all(|(_, _, _, whole)| *whole);

    (
        super::editor_table::table_cells_markdown(block_text, &cells),
        whole,
    )
}

pub(super) fn field_copy(s: &Screen, id: &str) -> Option<ClipboardContent> {
    let index = s.blocks.iter().position(|block| block.id == id)?;
    let block = &s.blocks[index];
    let (a, b) = block.edit.range();

    if a >= b {
        return None;
    }

    let numbers = editor_lists::numbers(&s.blocks);
    let read = live_read(block);
    let (from, to) = visible_span(&read, &block.edit.text);
    let markdown = match from < to && a <= from && b >= to {
        true => markdown::block_markdown(&live_block_text(block, numbers[index])),
        false => markdown::slice_markdown(&block.edit.text, read.delimiters(), a, b),
    };

    (!markdown.is_empty()).then(|| ClipboardContent::new(markdown))
}
