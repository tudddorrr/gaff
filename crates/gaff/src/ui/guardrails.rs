use std::fs;
use std::path::Path;

// A style call takes a token from `crate::theme`, never a number. Zero names no size at all,
// so it stands on its own.
const SIZED: &[&str] = &[
    ".padding(",
    ".px(",
    ".py(",
    ".pt(",
    ".pb(",
    ".pl(",
    ".pr(",
    ".gap(",
    ".w(",
    ".h(",
    ".size(",
    ".radius(",
    ".max_w(",
    ".min_w(",
    ".max_h(",
    ".min_h(",
];

// A copy call takes a message from `crate::text`, never a literal.
const COPY: &[&str] = &[".text(", ".placeholder(", ".label(", ".description("];

// Split, so this file does not name the string it forbids.
const COLOR: &str = concat!("Color::", "from_");

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).expect("src is readable") {
        let path = entry.expect("a dir entry").path();

        if path.is_dir() {
            sources(&path, out);

            continue;
        }

        // The two catalogues hold the only literals the app is allowed.
        if path
            .file_name()
            .is_some_and(|name| name == "theme.rs" || name == "text.rs")
        {
            continue;
        }

        let text = fs::read_to_string(&path).expect("a source file");

        out.push((path.display().to_string(), text));
    }
}

fn raw_value(line: &str, call: &str) -> bool {
    let Some(at) = line.find(call) else {
        return false;
    };
    let rest = &line[at + call.len()..];

    rest.starts_with(|letter: char| letter.is_ascii_digit()) && !rest.starts_with('0')
}

fn quoted(line: &str, call: &str) -> bool {
    let Some(at) = line.find(call) else {
        return false;
    };

    line[at + call.len()..].starts_with("(\"")
}

#[test]
fn ui_names_no_raw_value() {
    let mut files = Vec::new();

    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );

    assert!(files.len() > 5, "the walk found the sources");

    for (name, text) in files {
        for line in text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
        {
            for call in SIZED {
                assert!(
                    !raw_value(line, call),
                    "{name}: a raw value stands where a token belongs: {line}"
                );
            }

            for call in COPY {
                assert!(
                    !quoted(line, call),
                    "{name}: a literal stands where a message belongs: {line}"
                );
            }

            assert!(
                !line.contains(COLOR),
                "{name}: a raw colour stands outside the theme: {line}"
            );
        }
    }
}
