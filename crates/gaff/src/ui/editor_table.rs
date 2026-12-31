use rune::{Align as TextAlign, El, TextStyle, Transition, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextArea};

use crate::icons as marks;
use crate::screen::{LiveBlock, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, font, space, stroke};
use crate::ui::editor_read::with_links;
use crate::ui::markdown::table::{Align as ColumnAlign, Table, TableLayout, parse_layout};
use crate::ui::markdown::{self, Block};

pub(super) fn body(
    s: &Screen,
    k: &Kit,
    block: &LiveBlock,
    id: &str,
    locked: bool,
    focused: bool,
) -> El {
    let layout = parse_layout(&block.edit.text);
    let rows = layout.table.rows.len().max(1);
    let cols = layout.table.columns();
    let mut grid_rows = Vec::with_capacity(rows);

    for row_at in 0..rows {
        let cells: Vec<El> = (0..cols)
            .map(|col| cell(s, k, id, &layout, row_at, col, CellMode { locked, focused }))
            .collect();

        grid_rows.push(
            row()
                .key(format!("table-row-{id}-{row_at}"))
                .w_full()
                .equal_columns(cols)
                .items_stretch()
                .children(cells),
        );
    }

    let grid = col()
        .key(format!("table-grid-{id}"))
        .w_full()
        .border(stroke::HAIRLINE, k.c.border_base)
        .radius(k.radius.md)
        .clip_rounded(k.radius.md)
        .fill(k.c.page)
        .children(grid_rows);
    let mut root = col()
        .key(format!("table-{id}"))
        .w_full()
        .gap(space::SM)
        .child(grid);

    if focused && !locked {
        root = root.child(toolbar(k, id));
    }

    root
}

struct CellMode {
    locked: bool,
    focused: bool,
}

fn cell(
    s: &Screen,
    k: &Kit,
    id: &str,
    layout: &TableLayout,
    row_at: usize,
    col: usize,
    mode: CellMode,
) -> El {
    let CellMode { locked, focused } = mode;
    let rows = layout.table.rows.len().max(1);
    let cols = layout.table.columns();
    let table = &layout.table;
    let cell_text = table
        .rows
        .get(row_at)
        .and_then(|row| row.get(col))
        .cloned()
        .unwrap_or_default();
    let focused_cell = focused
        && !locked
        && s.table_edit
            .as_ref()
            .is_some_and(|edit| edit.block == id && edit.row == row_at && edit.col == col);
    let style = match row_at == 0 {
        true => TextStyle {
            weight: 600.0,
            ..theme::body_style(k)
        },
        false => theme::body_style(k),
    };
    let drawn = markdown::block_draw(Block::Text, &cell_text, k);
    let field = || {
        let paste_id = id.to_string();
        let edit = s
            .table_edit
            .as_ref()
            .expect("the focused cell holds an edit");

        TextArea::new(&edit.edit)
            .plain()
            .read_only(locked)
            .label(words::text(Message::Document).into_owned())
            .width(None)
            .auto_grow(1, 10000)
            .reveal_caret_on_focus(true)
            .return_inserts_newline(false)
            .spans(drawn.spans.clone())
            .conceal(drawn.hidden.clone())
            .replace_ranges(drawn.shown.clone())
            .on_edit({
                move |s: &mut Screen| {
                    &mut s
                        .table_edit
                        .as_mut()
                        .expect("the focused cell holds an edit")
                        .edit
                }
            })
            .on_input_paste(
                move |s: &mut Screen, content: &rune::ClipboardContent, _: &mut Tx| {
                    if s.paste_link_cell(&paste_id, content.text()) {
                        return true;
                    }

                    if !content.text().contains(['\n', '\r']) {
                        return false;
                    }

                    let cleaned = content
                        .text()
                        .replace("\r\n", " ")
                        .replace(['\n', '\r'], " ");

                    if let Some(edit) = s.table_edit.as_mut() {
                        edit.edit.insert(&cleaned);
                    }

                    true
                },
            )
            .on_key_preview({
                let id = id.to_string();

                move |s: &mut Screen, event: &rune::KeyEvent, tx: &mut Tx| {
                    s.table_key(&id, event, tx)
                }
            })
            .build(k)
            .key(Screen::table_field_key(id))
            .transition(Transition::none())
            .no_focus_ring()
    };
    let read = markdown::block_read(Block::Text, &cell_text, k);
    let find = super::editor_read::highlights(s, id, Some((row_at, col)), &read, k);
    let empty = cell_text.trim().is_empty();
    let shown = match empty {
        true => String::new(),
        false => read.shown.clone(),
    };
    let spans: Vec<rune::Span> = match (empty, focused_cell) {
        (true, _) => Vec::new(),
        (false, true) => read
            .spans
            .iter()
            .map(|span| {
                let mut span = span.clone();

                if span.underline.is_some() {
                    span.underline = Some(rune::Color::TRANSPARENT);
                }

                span
            })
            .collect(),
        (false, false) => read.spans.clone(),
    };
    let strikes: Vec<(usize, usize, Option<rune::Color>)> = read
        .strikes
        .iter()
        .map(|range| (range.start, range.end, Some(k.c.text_base)))
        .collect();
    let key = crate::screen::tables::cell_read_key(id, row_at, col);
    let id_for_press = id.to_string();
    let cell_for_press = cell_text.clone();
    let key_for_press = key.clone();
    let align = match table.align(col) {
        ColumnAlign::Left => TextAlign::Start,
        ColumnAlign::Center => TextAlign::Center,
        ColumnAlign::Right => TextAlign::End,
    };
    let mut view = text(shown)
        .font(style)
        .color(match focused_cell {
            true => rune::Color::TRANSPARENT,
            false => k.c.text_base,
        })
        .spans(spans)
        .strikes(strikes)
        .text_highlights(find)
        .w_full()
        .wrap_anywhere()
        .align(align)
        .selectable(true)
        .preserve_focus_on_press(true)
        .selection_color(k.selection())
        .transition(Transition::none())
        .key(key)
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            let link_press = s.take_link_press();

            if tx.mods().shift || locked {
                return;
            }

            s.clear_selection();

            let Some(point) = tx.press_point() else {
                return;
            };
            let (press_x, press_y) = (point.window_x, point.window_y);
            let editing = tx.mods().primary();
            let on_link = link_press.is_some_and(|[x, y, w, h]| {
                press_x >= x && press_x <= x + w && press_y >= y && press_y <= y + h
            });
            let (id, key, cell) = (
                id_for_press.clone(),
                key_for_press.clone(),
                cell_for_press.clone(),
            );

            tx.text_offset_at(
                key,
                point.window_x,
                point.window_y,
                move |s: &mut Screen, at: Option<usize>, tx: &mut Tx| {
                    let read = markdown::block_read(Block::Text, &cell, &theme::kit(true));
                    let raw = match at {
                        Some(at) => read.raw_at(&cell, at),
                        None => 0,
                    };

                    if on_link && !editing {
                        return;
                    }

                    s.focus_table_cell(&id, row_at, col, Some(raw));
                    tx.instant();
                },
            );
        });

    view = with_links(view, &read.links);

    if empty {
        view = view.h(font::SM * theme::LINE);
    }

    let mut cell_col = rune::col()
        .key(format!("cell-{id}-{row_at}-{col}"))
        .min_w(0.0)
        .min_h(font::SM * theme::LINE + space::SM * 2.0)
        .px(space::MD)
        .py(space::SM)
        .border_sides(
            [
                0.0,
                match col + 1 < cols {
                    true => stroke::HAIRLINE,
                    false => 0.0,
                },
                match row_at + 1 < rows {
                    true => stroke::HAIRLINE,
                    false => 0.0,
                },
                0.0,
            ],
            k.c.border_base,
        );

    if row_at == 0 {
        cell_col = cell_col.fill(k.c.pressed);
    }

    let mut inner = rune::col()
        .key(format!("cell-body-{id}-{row_at}-{col}"))
        .w_full();

    if focused_cell {
        inner = inner.child(field().pin(Some(0.0), Some(0.0), Some(0.0), None).w_full());
    }

    inner = inner.child(view);
    cell_col.child(inner)
}

fn tool_button(
    k: &Kit,
    key: &str,
    icon: &'static rune::Icon,
    label: Message,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    Button::new(words::text(label).into_owned())
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .leading_with(move |color| rune::icon(icon, font::MD).color(color))
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            press(s, tx);
            tx.instant();
        })
        .build(k)
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .radius(k.radius.sm)
        .key(key)
}

fn toolbar(k: &Kit, id: &str) -> El {
    let mut out = row()
        .key(format!("table-controls-{id}"))
        .w_full()
        .h(theme::ROW_HEIGHT)
        .gap(space::SM)
        .items_center()
        .justify_center();

    let add_row_id = id.to_string();
    out = out.child(tool_button(
        k,
        "table-add-row",
        &marks::ADD_ROW,
        Message::AddRow,
        move |s: &mut Screen, _: &mut Tx| s.table_add_row(&add_row_id),
    ));

    let remove_row_id = id.to_string();
    out = out.child(tool_button(
        k,
        "table-remove-row",
        &marks::REMOVE_ROW,
        Message::RemoveRow,
        move |s: &mut Screen, _: &mut Tx| s.table_remove_row(&remove_row_id),
    ));

    let add_col_id = id.to_string();
    out = out.child(tool_button(
        k,
        "table-add-column",
        &marks::ADD_COLUMN,
        Message::AddColumn,
        move |s: &mut Screen, _: &mut Tx| s.table_add_column(&add_col_id),
    ));

    let remove_col_id = id.to_string();
    out.child(tool_button(
        k,
        "table-remove-column",
        &marks::REMOVE_COLUMN,
        Message::RemoveColumn,
        move |s: &mut Screen, _: &mut Tx| s.table_remove_column(&remove_col_id),
    ))
}

pub(super) fn copy_source(
    blocks: Vec<(String, Block, String)>,
) -> impl Fn(&rune::TextSelection) -> Option<String> + 'static {
    move |selection| {
        let texts = selection.texts();
        let any_table = texts.iter().any(|text| {
            text.is_selected()
                && text
                    .key()
                    .is_some_and(|key| crate::screen::tables::parse_cell_read_key(key).is_some())
        });

        if !any_table {
            return None;
        }

        let mut out = String::new();

        for (id, kind, block_text) in &blocks {
            if *kind == Block::Table {
                let cells: Vec<(usize, usize, &rune::SelectedText)> = texts
                    .iter()
                    .filter(|text| text.is_selected())
                    .filter_map(|text| {
                        let (block, row, col) =
                            crate::screen::tables::parse_cell_read_key(text.key()?)?;

                        (&block == id).then_some((row, col, text))
                    })
                    .collect();

                if cells.is_empty() {
                    continue;
                }

                if !out.is_empty() {
                    out.push_str("\n\n");
                }

                out.push_str(&table_copy(block_text, &cells));
                continue;
            }

            if let Some(text) = texts.iter().find(|text| {
                text.is_selected()
                    && text.key().and_then(|key| key.strip_prefix("read-")) == Some(id.as_str())
            }) {
                if !out.is_empty() {
                    out.push_str("\n\n");
                }

                out.push_str(text.text());
            }
        }

        (!out.is_empty()).then_some(out)
    }
}

fn table_copy(block_text: &str, cells: &[(usize, usize, &rune::SelectedText)]) -> String {
    let layout = parse_layout(block_text);
    let table = &layout.table;
    let cols = table.columns();
    let total = table.rows.len().max(1) * cols;

    if cells.len() == total && cells.iter().all(|(_, _, text)| text.is_whole()) {
        return block_text.to_string();
    }

    if let [(row, col, text)] = cells {
        return cell_slice(table, *row, *col, text);
    }

    let mut partial = Table {
        rows: vec![vec![String::new(); cols]; table.rows.len().max(1)],
        aligns: table.aligns.clone(),
    };
    let mut header_selected = false;

    for (row, col, text) in cells {
        if *row == 0 {
            header_selected = true;
        }

        if *row < partial.rows.len() && *col < cols {
            partial.rows[*row][*col] = cell_slice(table, *row, *col, text);
        }
    }

    if !header_selected && !partial.rows.is_empty() {
        partial.rows[0] = table.rows.first().cloned().unwrap_or_default();
        partial.rows[0].resize(cols, String::new());
    }

    partial.serialize()
}

fn cell_slice(table: &Table, row: usize, col: usize, text: &rune::SelectedText) -> String {
    let cell = table
        .rows
        .get(row)
        .and_then(|row| row.get(col))
        .cloned()
        .unwrap_or_default();
    let read = markdown::block_read(Block::Text, &cell, &theme::kit(true));
    let range = text.range();
    let from = read.raw_at(&cell, range.start).min(cell.len());
    let to = read.raw_end(&cell, range.end).min(cell.len());

    cell.get(from..to).unwrap_or("").to_string()
}
