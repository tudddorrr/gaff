/// One code language a code block may hold: the fence token markdown writes, its name in the picker,
/// and the other fence spellings that stand for it.
pub struct CodeLanguage {
    pub token: &'static str,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
}

// The fence token is the code language name Rune's built-in highlighter reads.
pub const CODE_LANGUAGES: &[CodeLanguage] = &[
    CodeLanguage {
        token: "",
        name: "Plain text",
        aliases: &[
            "plain",
            "text",
            "txt",
            "plaintext",
            "log",
            "csv",
            "tsv",
            "raw",
            "none",
            "output",
            "ansi",
        ],
    },
    CodeLanguage {
        token: "angular-html",
        name: "Angular HTML",
        aliases: &[],
    },
    CodeLanguage {
        token: "asm",
        name: "Assembly",
        aliases: &["s"],
    },
    CodeLanguage {
        token: "astro",
        name: "Astro",
        aliases: &[],
    },
    CodeLanguage {
        token: "bash",
        name: "Bash",
        aliases: &["sh", "shell", "zsh", "shellscript", "shellsession"],
    },
    CodeLanguage {
        token: "bat",
        name: "Batch",
        aliases: &["batch", "batchfile", "dos", "cmd"],
    },
    CodeLanguage {
        token: "c",
        name: "C",
        aliases: &["h"],
    },
    CodeLanguage {
        token: "c3",
        name: "C3",
        aliases: &[],
    },
    CodeLanguage {
        token: "clojure",
        name: "Clojure",
        aliases: &["clj", "cljc", "cljs", "edn"],
    },
    CodeLanguage {
        token: "cmake",
        name: "CMake",
        aliases: &[],
    },
    CodeLanguage {
        token: "cpp",
        name: "C++",
        aliases: &["c++", "cc", "cxx", "hpp", "hh", "hxx"],
    },
    CodeLanguage {
        token: "csharp",
        name: "C#",
        aliases: &["c#", "cs"],
    },
    CodeLanguage {
        token: "css",
        name: "CSS",
        aliases: &[],
    },
    CodeLanguage {
        token: "cuda",
        name: "CUDA",
        aliases: &["cu", "cuh"],
    },
    CodeLanguage {
        token: "dart",
        name: "Dart",
        aliases: &[],
    },
    CodeLanguage {
        token: "diff",
        name: "Diff",
        aliases: &["patch", "git-commit", "git-rebase"],
    },
    CodeLanguage {
        token: "dockerfile",
        name: "Dockerfile",
        aliases: &["docker", "containerfile"],
    },
    CodeLanguage {
        token: "elixir",
        name: "Elixir",
        aliases: &["ex", "exs"],
    },
    CodeLanguage {
        token: "elm",
        name: "Elm",
        aliases: &[],
    },
    CodeLanguage {
        token: "erlang",
        name: "Erlang",
        aliases: &["erl", "hrl"],
    },
    CodeLanguage {
        token: "fortran",
        name: "Fortran",
        aliases: &["f90", "f95", "f03", "f08"],
    },
    CodeLanguage {
        token: "fortran-fixed-form",
        name: "Fortran Fixed Form",
        aliases: &["f", "f77", "for"],
    },
    CodeLanguage {
        token: "fsharp",
        name: "F#",
        aliases: &["f#", "fs", "fsi", "fsx"],
    },
    CodeLanguage {
        token: "gdresource",
        name: "Godot Resource",
        aliases: &["gdresource", "tres", "tscn"],
    },
    CodeLanguage {
        token: "gdscript",
        name: "GDScript",
        aliases: &["gd"],
    },
    CodeLanguage {
        token: "gdshader",
        name: "Godot Shader",
        aliases: &["gdshader", "gdshaderinc"],
    },
    CodeLanguage {
        token: "gleam",
        name: "Gleam",
        aliases: &[],
    },
    CodeLanguage {
        token: "glsl",
        name: "GLSL",
        aliases: &["glsl", "vert", "frag", "geom"],
    },
    CodeLanguage {
        token: "go",
        name: "Go",
        aliases: &["golang"],
    },
    CodeLanguage {
        token: "graphql",
        name: "GraphQL",
        aliases: &["gql"],
    },
    CodeLanguage {
        token: "groovy",
        name: "Groovy",
        aliases: &["gradle", "gsh", "gvy", "gy"],
    },
    CodeLanguage {
        token: "haskell",
        name: "Haskell",
        aliases: &["hs"],
    },
    CodeLanguage {
        token: "hlsl",
        name: "HLSL",
        aliases: &[],
    },
    CodeLanguage {
        token: "html",
        name: "HTML",
        aliases: &["htm"],
    },
    CodeLanguage {
        token: "java",
        name: "Java",
        aliases: &[],
    },
    CodeLanguage {
        token: "javascript",
        name: "JavaScript",
        aliases: &["js", "mjs", "cjs"],
    },
    CodeLanguage {
        token: "json",
        name: "JSON",
        aliases: &["jsonc"],
    },
    CodeLanguage {
        token: "json5",
        name: "JSON5",
        aliases: &[],
    },
    CodeLanguage {
        token: "jsonl",
        name: "JSON Lines",
        aliases: &[],
    },
    CodeLanguage {
        token: "jsx",
        name: "JSX",
        aliases: &[],
    },
    CodeLanguage {
        token: "julia",
        name: "Julia",
        aliases: &["jl"],
    },
    CodeLanguage {
        token: "kotlin",
        name: "Kotlin",
        aliases: &["kt", "kts"],
    },
    CodeLanguage {
        token: "latex",
        name: "LaTeX",
        aliases: &["tex"],
    },
    CodeLanguage {
        token: "less",
        name: "Less",
        aliases: &[],
    },
    CodeLanguage {
        token: "lisp",
        name: "Lisp",
        aliases: &["el", "elisp", "emacs-lisp", "lsp", "scheme", "scm"],
    },
    CodeLanguage {
        token: "lua",
        name: "Lua",
        aliases: &[],
    },
    CodeLanguage {
        token: "makefile",
        name: "Makefile",
        aliases: &["make", "mk"],
    },
    CodeLanguage {
        token: "markdown",
        name: "Markdown",
        aliases: &["md"],
    },
    CodeLanguage {
        token: "matlab",
        name: "MATLAB",
        aliases: &["octave"],
    },
    CodeLanguage {
        token: "mdx",
        name: "MDX",
        aliases: &[],
    },
    CodeLanguage {
        token: "nim",
        name: "Nim",
        aliases: &[],
    },
    CodeLanguage {
        token: "nix",
        name: "Nix",
        aliases: &[],
    },
    CodeLanguage {
        token: "objective-c",
        name: "Objective-C",
        aliases: &["objc", "objectivec", "m"],
    },
    CodeLanguage {
        token: "ocaml",
        name: "OCaml",
        aliases: &["ml", "mli"],
    },
    CodeLanguage {
        token: "pascal",
        name: "Pascal",
        aliases: &[
            "pas",
            "pp",
            "delphi",
            "dpr",
            "dpk",
            "lpr",
            "object-pascal",
            "objectpascal",
        ],
    },
    CodeLanguage {
        token: "perl",
        name: "Perl",
        aliases: &["pl", "pm"],
    },
    CodeLanguage {
        token: "php",
        name: "PHP",
        aliases: &[],
    },
    CodeLanguage {
        token: "powershell",
        name: "PowerShell",
        aliases: &["ps", "ps1", "psd1", "psm1", "pwsh"],
    },
    CodeLanguage {
        token: "proto",
        name: "Protobuf",
        aliases: &["protobuf"],
    },
    CodeLanguage {
        token: "python",
        name: "Python",
        aliases: &["py"],
    },
    CodeLanguage {
        token: "r",
        name: "R",
        aliases: &["rscript"],
    },
    CodeLanguage {
        token: "ruby",
        name: "Ruby",
        aliases: &["rb"],
    },
    CodeLanguage {
        token: "rust",
        name: "Rust",
        aliases: &["rs"],
    },
    CodeLanguage {
        token: "sass",
        name: "Sass",
        aliases: &[],
    },
    CodeLanguage {
        token: "scala",
        name: "Scala",
        aliases: &["sc", "sbt"],
    },
    CodeLanguage {
        token: "scss",
        name: "SCSS",
        aliases: &[],
    },
    CodeLanguage {
        token: "solidity",
        name: "Solidity",
        aliases: &["sol"],
    },
    CodeLanguage {
        token: "sql",
        name: "SQL",
        aliases: &[],
    },
    CodeLanguage {
        token: "svelte",
        name: "Svelte",
        aliases: &[],
    },
    CodeLanguage {
        token: "swift",
        name: "Swift",
        aliases: &[],
    },
    CodeLanguage {
        token: "terraform",
        name: "Terraform",
        aliases: &["tf", "tfvars", "hcl"],
    },
    CodeLanguage {
        token: "toml",
        name: "TOML",
        aliases: &[],
    },
    CodeLanguage {
        token: "typescript",
        name: "TypeScript",
        aliases: &["ts", "mts", "cts"],
    },
    CodeLanguage {
        token: "tsrx",
        name: "TSRX",
        aliases: &[],
    },
    CodeLanguage {
        token: "tsx",
        name: "TSX",
        aliases: &[],
    },
    CodeLanguage {
        token: "vue",
        name: "Vue",
        aliases: &[],
    },
    CodeLanguage {
        token: "wasm",
        name: "WebAssembly",
        aliases: &["wat"],
    },
    CodeLanguage {
        token: "wgsl",
        name: "WGSL",
        aliases: &[],
    },
    CodeLanguage {
        token: "xml",
        name: "XML",
        aliases: &["svg", "xsd"],
    },
    CodeLanguage {
        token: "yaml",
        name: "YAML",
        aliases: &["yml"],
    },
    CodeLanguage {
        token: "zig",
        name: "Zig",
        aliases: &["zon"],
    },
];

/// The catalog entry a stored fence token stands for, or none for a spelling the catalog does
/// not name.
pub fn find(token: &str) -> Option<&'static CodeLanguage> {
    let lower = token.trim().to_lowercase();

    CODE_LANGUAGES.iter().find(|entry| {
        entry.token.eq_ignore_ascii_case(&lower) || entry.aliases.contains(&lower.as_str())
    })
}

/// The name the picker shows for a stored code language. A block with no code language is Plain text.
pub fn label(code_language: Option<&str>) -> String {
    let Some(raw) = code_language else {
        return CODE_LANGUAGES[0].name.to_string();
    };

    match find(raw) {
        Some(entry) => entry.name.to_string(),
        None => raw.trim().to_string(),
    }
}

/// The catalog entry a stored code language counts as, or none for an unknown fence spelling.
pub fn entry_for(code_language: Option<&str>) -> Option<&'static CodeLanguage> {
    match code_language {
        None => Some(&CODE_LANGUAGES[0]),
        Some(raw) => find(raw),
    }
}

/// The catalog entry a stored code language counts as, for the highlight lookup.
pub fn entry(code_language: Option<&str>) -> &'static CodeLanguage {
    entry_for(code_language).unwrap_or(&CODE_LANGUAGES[0])
}

/// Where a block's code language stands in the catalog, so the picker opens on it.
pub fn position(code_language: Option<&str>) -> usize {
    let token = entry(code_language).token;

    CODE_LANGUAGES
        .iter()
        .position(|candidate| candidate.token == token)
        .unwrap_or(0)
}

/// The code languages whose name holds the query, in the catalog's order.
pub fn hits(query: &str) -> Vec<&'static CodeLanguage> {
    let query = query.trim().to_lowercase();

    CODE_LANGUAGES
        .iter()
        .filter(|entry| query.is_empty() || entry.name.to_lowercase().contains(&query))
        .collect()
}
