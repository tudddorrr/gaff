use super::*;
use crate::theme::font;
use rune_kit::Kit;

fn k() -> Kit {
    Kit::neutral(true)
}

fn covers(drawn: &BlockDraw, text: &str, word: &str) -> bool {
    let at = text.find(word).expect("the word is in the text") as u32;

    drawn
        .spans
        .iter()
        .any(|span| span.start == at && span.end == at + word.len() as u32)
}

// A heading steps down under the document's own title, so the two never read alike.
#[test]
fn a_heading_steps_down_under_the_title() {
    let expected = [
        font::XXXL,
        font::XXL,
        font::XL,
        font::LG,
        font::MD,
        font::SM,
    ];

    for (level, size) in (1..=6).zip(expected) {
        assert_eq!(
            heading_size(level),
            size,
            "heading {level} drew at the wrong step"
        );
    }

    assert!(heading_size(1) < font::XXXXL);
}

// The menus stop at four headings: one deeper reads smaller than the body and is no block a
// person picks.
#[test]
fn the_menus_offer_four_headings() {
    let deepest = BLOCKS
        .into_iter()
        .filter_map(|block| match block {
            Block::Heading(level) => Some(level),
            _ => None,
        })
        .max();

    assert_eq!(deepest, Some(4));
}

#[test]
fn a_kind_name_round_trips() {
    for block in [
        Block::Text,
        Block::Heading(2),
        Block::Bullet,
        Block::Numbered,
        Block::Task(false),
        Block::Task(true),
        Block::Quote,
        Block::Code,
        Block::Table,
        Block::Image,
        Block::Video,
        Block::Divider,
    ] {
        assert_eq!(Block::from_name(block.name()), Some(block));
    }

    assert_eq!(Block::from_name("columns"), None);
}

// A mark typed on a block with no kind of its own, or a new mark on an empty block, turns it
// into that block. A mark the block already is leaves it alone.
#[test]
fn a_typed_mark_turns_the_block() {
    assert_eq!(
        remark_block(Block::Text, "# "),
        Some((Block::Heading(1), String::new(), 2))
    );
    assert_eq!(
        remark_block(Block::Heading(1), "## "),
        Some((Block::Heading(2), String::new(), 3))
    );
    assert_eq!(
        remark_block(Block::Heading(1), "- "),
        Some((Block::Bullet, String::new(), 2))
    );
    assert_eq!(remark_block(Block::Bullet, "- item"), None);
    assert_eq!(
        remark_block(Block::Bullet, "[ ] task"),
        Some((Block::Task(false), "task".to_string(), 4))
    );
    assert_eq!(
        remark_block(Block::Bullet, "[x] done"),
        Some((Block::Task(true), "done".to_string(), 4))
    );
    assert_eq!(
        remark_block(Block::Text, "- [ ] task"),
        Some((Block::Task(false), "task".to_string(), 6))
    );
    assert_eq!(remark_block(Block::Text, "words"), None);
    assert_eq!(remark_block(Block::Code, "# "), None);
}

// Three dashes alone on a line become a divider, and a divider takes no typed mark.
#[test]
fn three_dashes_alone_become_a_divider() {
    assert_eq!(
        remark_block(Block::Text, "---"),
        Some((Block::Divider, String::new(), 3))
    );
    assert_eq!(remark_block(Block::Text, "words ---"), None);
    assert_eq!(remark_block(Block::Divider, "---"), None);
    assert!(block_read(Block::Divider, "", &k()).shown.is_empty());
}

// Every mark the pane draws lands on the text it belongs to, and nothing else.
#[test]
fn a_mark_covers_its_own_words() {
    let body = "Some **bold** and *slanted* and `code`";
    let drawn = block_draw(Block::Text, body, &k());

    assert!(covers(&drawn, body, "bold"), "bold is not drawn bold");
    assert!(
        covers(&drawn, body, "slanted"),
        "italic is not drawn slanted"
    );
    assert!(covers(&drawn, body, "code"), "code is not drawn as code");
    assert_eq!(
        drawn.spans.len(),
        3,
        "the marks drew something else: {:?}",
        drawn.spans
    );
}

// An empty heading draws a zero-width space at its size, so the line measures tall and the
// caret in it takes the heading's height.
#[test]
fn an_empty_heading_keeps_a_glyph_at_its_own_size() {
    let drawn = block_draw(Block::Heading(1), " ", &k());

    assert_eq!(
        drawn.shown,
        vec![(0..1, "\u{200b}".to_string())],
        "an empty heading drew the wrong glyph"
    );
    assert!(drawn.hidden.is_empty(), "an empty heading hid its space");
    assert_eq!(drawn.spans.len(), 1, "an empty heading drew something else");
    assert!(
        drawn.spans.iter().any(|span| span.start == 0
            && span.end == 1
            && span.weight == Some(600.0)
            && span.size == Some(heading_size(1))),
        "an empty heading drew at no size"
    );
    assert!(drawn.strikes.is_empty());
    assert!(drawn.links.is_empty());

    let worded = block_draw(Block::Heading(1), "Title", &k());

    assert!(worded.shown.is_empty(), "a worded heading showed a glyph");
    assert!(worded.hidden.is_empty());
    assert_eq!(worded.spans.len(), 1);
    assert!(
        worded
            .spans
            .iter()
            .any(|span| span.start == 0 && span.end == 5 && span.size == Some(heading_size(1)))
    );
}

// A mark stays inside the text it draws, so a span never reaches past the field.
#[test]
fn no_span_reaches_past_the_text() {
    for (kind, text) in [
        (
            Block::Text,
            "Some **bold** and `code` and a [link](https://example.com)",
        ),
        (Block::Code, "let x = 1;"),
    ] {
        let drawn = block_draw(kind, text, &k());

        for span in &drawn.spans {
            assert!(span.start <= span.end, "a span runs backwards");
            assert!(
                (span.end as usize) <= text.len(),
                "a span reaches past the text"
            );
        }
    }
}

// A block read as text shows its words without the inline marks, its styling lands on those
// words, and a press on the read text maps back onto the block's own text.
#[test]
fn a_read_block_takes_its_marks_out() {
    let read = block_read(Block::Text, "Some **bold** and `code`", &k());

    assert_eq!(read.shown, "Some bold and code");
    assert!(
        read.spans
            .iter()
            .any(|span| span.start == 5 && span.end == 9),
        "bold lost its place: {:?}",
        read.spans
    );
    let body = "Some **bold** and `code`";

    assert_eq!(read.raw_at(body, 5), 7);
    assert_eq!(read.raw_end(body, 9), 11);
    assert_eq!(read.raw_at(body, 9), 13);
}

// A mark wraps the selection, and a second press takes it off again.
#[test]
fn a_mark_wraps_and_unwraps_the_selection() {
    let body = "alpha beta";
    let at = body.find("beta").unwrap();
    let (text, a, b) = toggle_mark(body, at, at + 4, "**", "**");

    assert_eq!(text, "alpha **beta**");
    assert_eq!(&text[a..b], "beta");

    let (back, a, b) = toggle_mark(&text, a, b, "**", "**");

    assert_eq!(back, "alpha beta");
    assert_eq!(&back[a..b], "beta");

    // A selection with air around it wraps only the words.
    let (text, a, b) = toggle_mark("one two", 3, 8, "*", "*");
    assert_eq!(text, "one *two*");
    assert_eq!(&text[a..b], "two");
}

// Italic inside bold is its own mark, so the two never take each other off.
#[test]
fn italic_inside_bold_is_a_mark_of_its_own() {
    let body = "**beta**";
    let (text, a, b) = toggle_mark(body, 2, 6, "*", "*");

    assert_eq!(text, "***beta***");
    assert_eq!(&text[a..b], "beta");

    let (back, a, b) = toggle_mark(&text, a, b, "*", "*");

    assert_eq!(back, "**beta**");
    assert_eq!(&back[a..b], "beta");
}

// Bold and italic on one word share one run of stars, and a mark nested in another word
// still draws and hides its own stars.
#[test]
fn bold_and_italic_nest_in_star_runs() {
    let k = k();
    let body = "***word***";
    let drawn = block_draw(Block::Text, body, &k);

    assert!(
        drawn.spans.iter().any(|span| span.start == 3
            && span.end == 7
            && span.italic
            && span.weight == Some(600.0)),
        "the word lost its bold italic: {:?}",
        drawn.spans
    );
    assert!(!block_read(Block::Text, body, &k).shown.contains('*'));

    let mixed = "**hello *world***";
    let drawn = block_draw(Block::Text, mixed, &k);
    let world = mixed.find("world").unwrap() as u32;

    assert!(
        drawn
            .spans
            .iter()
            .any(|span| span.start == world && span.end == world + 5 && span.italic),
        "the inner italic missed its words: {:?}",
        drawn.spans
    );
    assert!(!block_read(Block::Text, mixed, &k).shown.contains('*'));
}

// Strikethrough and underline each land on their words and keep their marks out.
#[test]
fn a_strike_and_an_underline_cover_their_words() {
    let k = k();
    let drawn = block_draw(Block::Text, "say ~~no~~ and <u>yes</u>", &k);

    assert!(
        drawn
            .strikes
            .iter()
            .any(|range| &"say ~~no~~ and <u>yes</u>"[range.clone()] == "no"),
        "the strike missed its words: {:?}",
        drawn.strikes
    );
    let yes = "say ~~no~~ and <u>yes</u>".find("yes").unwrap() as u32;

    assert!(
        drawn
            .spans
            .iter()
            .any(|span| span.start == yes && span.end == yes + 3 && span.underline.is_some()),
        "the underline missed its words: {:?}",
        drawn.spans
    );
    assert!(
        !block_read(Block::Text, "say ~~no~~ and <u>yes</u>", &k)
            .shown
            .contains("~~")
    );
}

// Heading 5 and 6 keep their own names, so a legacy body with ##### still draws and reloads
// at its own step under the menus that stop at Heading 4.
#[test]
fn headings_five_and_six_keep_their_names() {
    assert_eq!(Block::of_line("##### five"), Block::Heading(5));
    assert_eq!(
        Block::from_name(Block::Heading(5).name()),
        Some(Block::Heading(5))
    );
    assert_eq!(Block::of_line("###### six"), Block::Heading(6));
    assert_eq!(
        Block::from_name(Block::Heading(6).name()),
        Some(Block::Heading(6))
    );
    assert_eq!(
        remark_block(Block::Text, "##### "),
        Some((Block::Heading(5), String::new(), 6))
    );
}

// Clearing formatting keeps literal stars and underscores that were never marks.
#[test]
fn clearing_keeps_literal_characters() {
    let body = "my_variable_name and 2 * 3 * 4";
    let (plain, _, _) = clear_marks(body, 0, body.len());
    assert_eq!(plain, body);

    let body = "**bold** stays";
    let (bold, _, _) = clear_marks(body, 0, body.len());
    assert_eq!(bold, "bold stays");
}

// A mark nests inside another one.
#[test]
fn a_strike_shows_inside_an_underline() {
    let body = "<u>~~no~~</u>";
    let drawn = block_draw(Block::Text, body, &k());

    assert_eq!(drawn.strikes, vec![5..7]);
    assert!(
        drawn
            .spans
            .iter()
            .any(|span| span.start == 3 && span.end == 9 && span.underline.is_some()),
        "the underline missed its words: {:?}",
        drawn.spans
    );

    let read = block_read(Block::Text, body, &k());

    assert_eq!(read.shown, "no");
    assert_eq!(read.strikes, vec![0..2]);
    assert!(
        read.spans
            .iter()
            .any(|span| span.start == 0 && span.end == 2 && span.underline.is_some()),
        "the read underline missed its words: {:?}",
        read.spans
    );
}

// A mark inside code or a link's address is no mark the selection carries.
#[test]
fn a_mark_inside_code_or_a_link_address_does_not_count() {
    assert!(!carries_mark("`<u>no</u>`", 4, 6, "<u>", "</u>"));
    assert!(!carries_mark("[x](<u>u</u>)", 7, 8, "<u>", "</u>"));
}

// Clear formatting takes off the marks around and inside the selection, and keeps the words.
#[test]
fn clearing_a_selection_takes_every_mark_off() {
    let body = "**bold** and ~~gone~~ and <u>line</u>";
    let (plain, a, b) = clear_marks(body, 0, body.len());

    assert_eq!(plain, "bold and gone and line");
    assert_eq!(&plain[a..b], "bold and gone and line");

    let (one, _, _) = clear_marks("**bold** plain", 0, 8);
    assert_eq!(one, "bold plain");
}

// The `>` marks a nested quote carries inside one quote block stay out of the words, and the
// nested line reads cleanly.
#[test]
fn a_nested_quote_hides_its_mark_and_reads_clean() {
    let k = k();
    let body = "A blockquote with a trailing attribution.\n\n> And a nested quote inside it.\n\n— Somebody";
    let nested = body.find("> ").unwrap();
    let drawn = block_draw(Block::Quote, body, &k);

    assert_eq!(
        drawn.hidden,
        vec![nested..nested + 2],
        "the nested mark stayed visible"
    );

    let read = block_read(Block::Quote, body, &k);

    assert_eq!(
        read.shown,
        "A blockquote with a trailing attribution.\n\nAnd a nested quote inside it.\n\n— Somebody"
    );

    let body = "outer\n\n> *nested* words";
    let read = block_read(Block::Quote, body, &k);

    assert_eq!(read.shown, "outer\n\nnested words");
}

// Each nested quote line steps in 16 px and carries its own bar in the quote's colour.
#[test]
fn a_nested_quote_steps_in_and_draws_a_second_bar() {
    let k = k();
    let body = "Outer\n> Inner\n> > Deeper\n\nEnd";
    let drawn = block_draw(Block::Quote, body, &k);

    assert_eq!(
        drawn.line_layouts.len(),
        3,
        "the quote layouts missed a line"
    );
    assert_eq!(drawn.line_layouts[0], rune::LineLayout::default());
    assert_eq!(drawn.line_layouts[1].first_line_x, 16.0);
    assert_eq!(drawn.line_layouts[1].wrap_x, 16.0);
    assert_eq!(drawn.line_layouts[2].first_line_x, 16.0);
    assert_eq!(drawn.line_layouts[2].wrap_x, 16.0);

    let inner = body.find("> Inner").unwrap();
    let deeper = body.find("> > Deeper").unwrap();

    assert_eq!(drawn.line_fills.len(), 2, "the bars missed a nested line");
    assert_eq!(drawn.line_fills[0].range(), inner..inner + "> Inner".len());
    assert_eq!(
        drawn.line_fills[1].range(),
        deeper..deeper + "> > Deeper".len()
    );

    for fill in &drawn.line_fills {
        let (width, color) = fill.left_bar_spec().expect("a nested line drew no bar");

        assert_eq!(width, crate::theme::space::XXS);
        assert_eq!(color, k.c.text_faint);
    }

    let read = block_read(Block::Quote, body, &k);
    let shown_inner = read.shown.find("Inner").unwrap();
    let shown_deeper = read.shown.find("Deeper").unwrap();

    assert_eq!(read.shown, "Outer\nInner\nDeeper\n\nEnd");
    assert_eq!(read.line_layouts, drawn.line_layouts);
    assert_eq!(read.line_fills.len(), 2);
    assert_eq!(read.line_fills[0].range(), shown_inner..shown_inner + 5);
    assert_eq!(read.line_fills[1].range(), shown_deeper..shown_deeper + 6);
}

// A quote with no nested lines draws no step and no second bar.
#[test]
fn a_flat_quote_leaves_the_second_bar_alone() {
    let k = k();
    let drawn = block_draw(Block::Quote, "One line\n\nSecond para", &k);

    assert!(drawn.line_layouts.is_empty());
    assert!(drawn.line_fills.is_empty());
}

fn block<'a>(kind: Block, text: &'a str) -> BlockText<'a> {
    BlockText {
        kind,
        text,
        depth: 0,
        numbered: 0,
        code_language: None,
        title: None,
        alt: None,
    }
}

// Copying a block writes the same markdown the server derives for a model or a share.
#[test]
fn a_block_writes_its_markdown() {
    let mut numbered = block(Block::Numbered, "three");
    numbered.numbered = 3;

    assert_eq!(block_markdown(&block(Block::Heading(2), "Head")), "## Head");
    assert_eq!(block_markdown(&numbered), "3. three");

    let mut nested = block(Block::Bullet, "one\ntwo");
    nested.depth = 1;
    assert_eq!(block_markdown(&nested), "  - one\ntwo");

    assert_eq!(
        block_markdown(&block(Block::Task(false), "open")),
        "- [ ] open"
    );
    assert_eq!(
        block_markdown(&block(Block::Task(true), "done")),
        "- [x] done"
    );
    assert_eq!(
        block_markdown(&block(Block::Quote, "Outer\n\nInner")),
        "> Outer\n>\n> Inner"
    );
    assert_eq!(block_markdown(&block(Block::Divider, "")), "---");
    assert_eq!(block_markdown(&block(Block::Text, "")), "");

    let mut code = block(Block::Code, "let x = 1;");
    code.code_language = Some("rust");
    code.title = Some("main.rs");
    assert_eq!(block_markdown(&code), "```rust main.rs\nlet x = 1;\n```");

    let mut titled = block(Block::Code, "plain");
    titled.title = Some("notes.txt");
    assert_eq!(block_markdown(&titled), "```text notes.txt\nplain\n```");

    let mut image = block(Block::Image, "https://example.test/a.png");
    image.alt = Some("A shot");
    assert_eq!(
        block_markdown(&image),
        "![A shot](https://example.test/a.png)"
    );
    assert_eq!(
        block_markdown(&block(Block::Video, "https://youtu.be/x")),
        "https://youtu.be/x"
    );
    assert_eq!(
        block_markdown(&block(Block::Table, "| A |\n| --- |\n| B |")),
        "| A |\n| --- |\n| B |"
    );
}

// Blocks join with a blank line, adjacent list items with one newline, and blank blocks add one.
#[test]
fn block_markdown_joins_like_the_server() {
    let pieces = vec![
        (0, Block::Heading(1), "# Head".to_string()),
        (1, Block::Bullet, "- one".to_string()),
        (2, Block::Bullet, "- two".to_string()),
        (4, Block::Text, "after".to_string()),
    ];

    assert_eq!(join_markdown(&pieces), "# Head\n\n- one\n- two\n\n\nafter");
}

// A slice that crosses two separate marks drops the closing and opening delimiters it cuts.
#[test]
fn a_partial_slice_drops_crossed_delimiters_on_both_sides() {
    let text = "**a** plain **b**";
    let read = block_read(Block::Text, text, &k());
    let from = read.raw_at(text, 0);
    let to = read.raw_end(text, "a plain b".len());

    assert_eq!(
        slice_markdown(text, read.delimiters(), from, to),
        "a plain b"
    );
}

// Every markdown shape a paste names, and the block it becomes.
#[test]
fn a_pasted_markdown_line_becomes_the_block_it_names() {
    let cases: [(&str, Block, &str); 17] = [
        ("# Head", Block::Heading(1), "Head"),
        ("### Deep", Block::Heading(3), "Deep"),
        ("####### Seven", Block::Text, "####### Seven"),
        ("- one", Block::Bullet, "one"),
        ("1. one", Block::Numbered, "one"),
        ("- [ ] open", Block::Task(false), "open"),
        ("- [x] done", Block::Task(true), "done"),
        ("- [ ]", Block::Task(false), ""),
        ("> quoted", Block::Quote, "quoted"),
        ("---", Block::Divider, ""),
        ("**bold** words", Block::Text, "**bold** words"),
        (
            "![A shot](https://example.test/a.png)",
            Block::Image,
            "https://example.test/a.png",
        ),
        (
            "| A |\n| --- |\n| B |",
            Block::Table,
            "| A |\n| --- |\n| B |",
        ),
        ("```\nplain\n```", Block::Code, "plain"),
        (
            "```rust main.rs\nfn main() {}\n```",
            Block::Code,
            "fn main() {}",
        ),
        ("one", Block::Text, "one"),
        ("one\ntwo", Block::Text, "one"),
    ];

    for (markdown, kind, text) in cases {
        let blocks = pasted_blocks(markdown);

        assert!(!blocks.is_empty(), "{markdown:?} named no block");
        assert_eq!(blocks[0].kind, kind, "{markdown:?} became the wrong kind");
        assert_eq!(blocks[0].text, text, "{markdown:?} kept the wrong words");
    }
}

#[test]
fn a_pasted_fence_keeps_its_code_language_and_title() {
    let with_language = &pasted_blocks("```rust main.rs\nfn main() {}\n```")[0];

    assert_eq!(with_language.code_language.as_deref(), Some("rust"));
    assert_eq!(with_language.title.as_deref(), Some("main.rs"));

    let plain = &pasted_blocks("```text note\nx\n```")[0];

    assert_eq!(plain.code_language, None);
    assert_eq!(plain.title.as_deref(), Some("note"));
}

#[test]
fn pasted_lines_split_where_a_block_starts_and_blank_lines_add_none() {
    let blocks = pasted_blocks("Before.\n\n| A |\n| --- |\n| B |\n\nAfter.\n- one\n    - four");

    assert_eq!(
        blocks
            .iter()
            .map(|block| (block.kind, block.depth))
            .collect::<Vec<_>>(),
        vec![
            (Block::Text, 0),
            (Block::Table, 0),
            (Block::Text, 0),
            (Block::Bullet, 0),
            (Block::Bullet, 1),
        ]
    );
    assert_eq!(blocks[1].text, "| A |\n| --- |\n| B |");
}

#[test]
fn a_pasted_quote_keeps_its_lines_in_one_block() {
    let blocks = pasted_blocks("> one\n> > two");

    assert_eq!(blocks.len(), 1, "the quote split into more than one block");
    assert_eq!(blocks[0].kind, Block::Quote);
    assert_eq!(blocks[0].text, "one\n> two");
}
