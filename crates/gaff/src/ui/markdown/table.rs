use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    fn marker(self) -> &'static str {
        match self {
            Align::Left => "---",
            Align::Center => ":---:",
            Align::Right => "---:",
        }
    }

    fn from_marker(cell: &str) -> Option<Align> {
        let cell = cell.trim();

        if cell.is_empty() || !cell.chars().all(|c| c == '-' || c == ':') || !cell.contains('-') {
            return None;
        }

        Some(match (cell.starts_with(':'), cell.ends_with(':')) {
            (true, true) => Align::Center,
            (false, true) => Align::Right,
            _ => Align::Left,
        })
    }
}

/// Row zero is the header; the rest are body rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub aligns: Vec<Align>,
}

#[derive(Clone, Debug)]
pub struct TableLayout {
    pub table: Table,
    cells: Vec<Vec<Option<Range<usize>>>>,
}

impl TableLayout {
    pub fn cell_range(&self, row: usize, col: usize) -> Option<Range<usize>> {
        self.cells.get(row)?.get(col)?.clone()
    }
}

impl Table {
    pub fn starter() -> Table {
        Table {
            rows: vec![vec![String::new(); 2], vec![String::new(); 2]],
            aligns: vec![Align::Left; 2],
        }
    }

    pub fn columns(&self) -> usize {
        self.rows
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(self.aligns.len())
            .max(1)
    }

    pub fn parse(text: &str) -> Table {
        parse_layout(text).table
    }

    pub fn align(&self, col: usize) -> Align {
        self.aligns.get(col).copied().unwrap_or_default()
    }

    pub fn insert_row_below(&mut self, row: usize) {
        let cols = self.columns();
        let at = (row + 1).min(self.rows.len());

        self.rows.insert(at, vec![String::new(); cols]);
        self.pad();
    }

    pub fn insert_col_after(&mut self, col: usize) {
        let cols = self.columns();
        let at = (col + 1).min(cols);

        for row in &mut self.rows {
            row.resize(cols, String::new());
            row.insert(at, String::new());
        }

        self.aligns.resize(cols, Align::Left);
        self.aligns.insert(at, Align::Left);
    }

    pub fn remove_row(&mut self, row: usize) {
        if self.rows.len() > 1 && row < self.rows.len() {
            self.rows.remove(row);
        }
    }

    pub fn remove_col(&mut self, col: usize) {
        let cols = self.columns();

        if cols <= 1 || col >= cols {
            return;
        }

        for row in &mut self.rows {
            row.resize(cols, String::new());
            row.remove(col);
        }

        if col < self.aligns.len() {
            self.aligns.remove(col);
        }

        self.pad();
    }

    pub fn serialize(&self) -> String {
        let mut table = self.clone();

        table.pad();

        let cols = table.columns();
        let header = table.rows.first().cloned().unwrap_or_default();
        let mut out = String::new();

        out.push_str(&row_line(&header, cols));
        out.push('\n');
        out.push_str(&row_line(
            &(0..cols)
                .map(|at| table.align(at).marker().to_string())
                .collect::<Vec<_>>(),
            cols,
        ));

        for row in table.rows.iter().skip(1) {
            out.push('\n');
            out.push_str(&row_line(row, cols));
        }

        out
    }

    pub fn from_lines(text: &str) -> Table {
        let rows: Vec<Vec<String>> = text
            .lines()
            .map(|line| vec![line.trim_end().to_string()])
            .collect();
        let rows = match rows.is_empty() {
            true => vec![vec![String::new()]],
            false => rows,
        };

        Table {
            rows,
            aligns: vec![Align::Left],
        }
    }

    fn pad(&mut self) {
        let cols = self.columns();

        if self.rows.is_empty() {
            self.rows.push(vec![String::new(); cols]);
        }

        self.aligns.resize(cols, Align::Left);

        for row in &mut self.rows {
            row.resize(cols, String::new());
        }
    }
}

fn escape_cell(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    let mut escaped = false;

    for ch in cell.chars() {
        let ch = match ch {
            '\n' | '\r' => ' ',
            other => other,
        };

        if ch == '|' && !escaped {
            out.push('\\');
        }

        out.push(ch);
        escaped = ch == '\\' && !escaped;
    }

    out
}

fn unescape_cell(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            out.push('|');
            chars.next();
        } else {
            out.push(ch);
        }
    }

    out
}

pub fn cell_offset_to_raw(cell: &str, offset: usize) -> usize {
    let offset = offset.min(cell.len());
    let extra = cell[..offset].chars().filter(|ch| *ch == '|').count();

    offset + extra
}

pub fn raw_offset_to_cell(cell: &str, raw_offset: usize) -> usize {
    let mut raw = 0;
    let mut text = 0;

    for ch in cell.chars() {
        let step = match ch {
            '|' => 2,
            other => other.len_utf8(),
        };

        if raw + step > raw_offset {
            break;
        }

        raw += step;
        text += ch.len_utf8();
    }

    text
}

fn row_line(cells: &[String], cols: usize) -> String {
    let cells: Vec<String> = (0..cols)
        .map(|at| escape_cell(cells.get(at).map(String::as_str).unwrap_or("")))
        .collect();

    format!("| {} |", cells.join(" | "))
}

fn lines_with_offsets(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut at = 0;

    for piece in text.split_inclusive('\n') {
        let line = piece.strip_suffix('\n').unwrap_or(piece);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let start = at;

        at += piece.len();

        if !line.trim().is_empty() {
            out.push((start, line));
        }
    }

    out
}

// The cell texts and their raw byte ranges in the block, keeping escaped pipes inside a cell.
fn split_cells(line: &str, base: usize) -> Vec<(String, Range<usize>)> {
    let bytes = line.as_bytes();
    let mut pipes = Vec::new();
    let mut at = 0;

    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
            continue;
        }

        if bytes[at] == b'|' {
            pipes.push(at);
        }

        at += 1;
    }

    let lead = line.len() - line.trim_start().len();
    let end = line.trim_end().len();

    if lead >= end {
        return Vec::new();
    }

    let start = match bytes[lead] == b'|' {
        true => lead + 1,
        false => lead,
    };
    let stop = match bytes[end - 1] == b'|' && end > start {
        true => end - 1,
        false => end,
    };

    let boundaries: Vec<(usize, usize)> = {
        let mut bounds = Vec::new();
        let mut from = start;

        for pipe in pipes {
            if pipe >= start && pipe < stop {
                bounds.push((from, pipe));
                from = pipe + 1;
            }
        }

        bounds.push((from, stop));
        bounds
    };

    boundaries
        .into_iter()
        .map(|(from, to)| {
            let raw = &line[from..to];
            let trimmed = raw.trim();
            let cell = unescape_cell(trimmed);
            let at = from + (raw.len() - raw.trim_start().len());
            let range = base + at..base + at + trimmed.len();

            (cell, range)
        })
        .collect()
}

fn separator_line(line: &str, base: usize) -> Option<Vec<Align>> {
    let cells = split_cells(line, base);

    if cells.is_empty() {
        return None;
    }

    cells
        .into_iter()
        .map(|(cell, _)| Align::from_marker(&cell))
        .collect()
}

pub fn parse_separator(line: &str) -> Option<Vec<Align>> {
    separator_line(line, 0)
}

pub fn parse_layout(text: &str) -> TableLayout {
    let lines = lines_with_offsets(text);

    if lines.is_empty() {
        let table = Table::starter();
        let rows = table.rows.len();
        let cols = table.columns();

        return TableLayout {
            table,
            cells: vec![vec![None; cols]; rows],
        };
    }

    let separator = lines
        .get(1)
        .and_then(|(base, line)| separator_line(line, *base));
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cells: Vec<Vec<Option<Range<usize>>>> = Vec::new();
    let mut aligns: Vec<Align> = separator.clone().unwrap_or_default();

    for (index, (base, line)) in lines.iter().enumerate() {
        if separator.is_some() && index == 1 {
            continue;
        }

        let parsed = split_cells(line, *base);

        if parsed.is_empty() {
            continue;
        }

        let row = parsed.iter().map(|(cell, _)| cell.clone()).collect();
        let ranges = parsed.into_iter().map(|(_, range)| Some(range)).collect();

        rows.push(row);
        cells.push(ranges);
    }

    let cols = rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(aligns.len())
        .max(1);

    if rows.is_empty() {
        let table = Table::starter();

        return TableLayout {
            table,
            cells: vec![vec![None; cols]; 2],
        };
    }

    aligns.resize(cols, Align::Left);

    for row in &mut rows {
        row.resize(cols, String::new());
    }

    for row in &mut cells {
        row.resize(cols, None);
    }

    TableLayout {
        table: Table { rows, aligns },
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_starter_table_is_two_empty_columns_and_two_rows() {
        let table = Table::starter();

        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.columns(), 2);
        assert!(
            table
                .rows
                .iter()
                .all(|row| row.iter().all(String::is_empty))
        );
        assert_eq!(table.serialize(), "|  |  |\n| --- | --- |\n|  |  |");
    }

    #[test]
    fn alignment_colons_round_trip_per_column() {
        let text = "| Area | State | Open |\n| :--- | :---: | ---: |\n| Blocks | In review | 3 |";
        let table = Table::parse(text);

        assert_eq!(table.align(0), Align::Left);
        assert_eq!(table.align(1), Align::Center);
        assert_eq!(table.align(2), Align::Right);
        assert_eq!(table.rows[1][1], "In review");
        assert_eq!(
            table.serialize(),
            "| Area | State | Open |\n| --- | :---: | ---: |\n| Blocks | In review | 3 |"
        );
    }

    #[test]
    fn cell_ranges_cover_the_trimmed_words_in_the_block() {
        let text = "| Area | State |\n| --- | :---: |\n| Markdown **tables** | In review |";
        let layout = parse_layout(text);
        let range = layout.cell_range(1, 0).expect("a cell range");

        assert_eq!(&text[range], "Markdown **tables**");
        assert!(layout.cell_range(2, 0).is_none());
    }

    #[test]
    fn adding_and_removing_rows_and_columns_keeps_the_grid_rectangular() {
        let mut table = Table::parse("| A | B |\n| --- | ---: |\n| 1 | 2 |");

        table.insert_row_below(1);
        assert_eq!(table.rows.len(), 3);
        assert_eq!(table.rows[2], vec!["", ""]);

        table.insert_col_after(0);
        assert_eq!(table.columns(), 3);
        assert_eq!(table.align(0), Align::Left);
        assert_eq!(table.align(1), Align::Left);
        assert_eq!(table.align(2), Align::Right);

        table.remove_col(1);
        assert_eq!(table.columns(), 2);
        assert_eq!(table.align(1), Align::Right);

        table.remove_row(2);
        assert_eq!(table.rows.len(), 2);
    }

    #[test]
    fn a_pipe_in_a_cell_stays_inside_its_column() {
        let mut table = Table::parse("| A | B |\n| --- | --- |\n| one | two |");
        table.rows[1][0] = "one|two".to_string();
        let text = table.serialize();
        let parsed = Table::parse(&text);

        assert_eq!(parsed.rows[1][0], "one|two");
        assert_eq!(parsed.columns(), 2);
        assert_eq!(cell_offset_to_raw("one|two", 4), 5);
        assert_eq!(raw_offset_to_cell("one|two", 5), 4);
    }

    #[test]
    fn a_cell_newline_never_breaks_the_table() {
        let mut table = Table::parse("| A | B |\n| --- | --- |\n| one | two |");

        table.rows[1][0] = "one\ntwo".to_string();

        assert_eq!(
            table.serialize(),
            "| A | B |\n| --- | --- |\n| one two | two |"
        );
    }

    #[test]
    fn words_become_a_one_column_table() {
        let table = Table::from_lines("Plan \nnext");

        assert_eq!(table.serialize(), "| Plan |\n| --- |\n| next |");
    }
}
