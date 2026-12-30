//! Markdown, by the rules of Text::ANSI::Highlight (t/02_markdown.t):
//! the code in the fences by its language, and the text around them
//! as Markdown.

use ansi_cli::highlight::{Highlighter, code, highlight_file, markdown};
use std::sync::Mutex;

/// A highlighter which colors every line which is not empty: 31 for
/// Markdown, 32 for perl, 33 for bash, 34 for c; and keeps what it is
/// given
#[derive(Default)]
struct Fake {
    given: Mutex<Vec<(String, String)>>,
}

impl Highlighter for Fake {
    fn language(&self, name: &str) -> Option<String> {
        ["perl", "bash", "c", "yaml", "jinja"]
            .contains(&name)
            .then(|| name.to_string())
    }
    fn highlight(&self, language: &str, text: &str) -> Option<String> {
        self.given
            .lock()
            .unwrap()
            .push((language.into(), text.into()));
        let n = match language {
            "markdown" => 31,
            "perl" => 32,
            "bash" => 33,
            "c" => 34,
            "yaml" => 35,
            "jinja" => 36,
            _ => return None,
        };
        Some(
            text.split_inclusive('\n')
                .map(|l| match l.strip_suffix('\n') {
                    Some("") => "\n".to_string(),
                    Some(b) => format!("\x1b[{n}m{b}\x1b[0m\n"),
                    None => format!("\x1b[{n}m{l}\x1b[0m"),
                })
                .collect(),
        )
    }
    fn markdown(&self) -> bool {
        true
    }
}

fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("\x1b[") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        rest = &after[after.find('m').unwrap() + 1..];
    }
    out + rest
}

/// The lines in colors, by their text
fn line<'a>(out: &'a str, text: &str) -> &'a str {
    out.split_inclusive('\n')
        .find(|l| strip(l).trim_end_matches(['\r', '\n']) == text)
        .unwrap_or_else(|| panic!("no line {text:?} in {out:?}"))
}

const MD: &str = "# Title

Some *text* and `code`.

```perl
my $x = 1; # perl
__DATA__
foo
```

After the block: f() { echo; }

~~~bash
f() { echo \"$HOME\"; } # sh
[[ $a == b ]] && f # sh
~~~

   ````c
   int x = 1; /* ``` in a longer fence */
   ````

```
no language
```

```nosuchlanguage
foo bar
```

## Last
";

#[test]
fn fences_and_text() {
    let h = Fake::default();
    let out = markdown(&h, MD).expect("colored");
    assert_eq!(strip(&out), MD);
    for l in [
        "```perl",
        "```",
        "~~~bash",
        "~~~",
        "   ````c",
        "   ````",
        "no language",
        "foo bar",
    ] {
        assert_eq!(line(&out, l), format!("{l}\n"), "as it is: {l}");
    }
    assert_eq!(
        line(&out, "my $x = 1; # perl"),
        "\x1b[32mmy $x = 1; # perl\x1b[0m\n"
    );
    assert!(line(&out, "[[ $a == b ]] && f # sh").starts_with("\x1b[33m"));
    assert!(line(&out, "   int x = 1; /* ``` in a longer fence */").starts_with("\x1b[34m"));
    assert_eq!(line(&out, "# Title"), "\x1b[31m# Title\x1b[0m\n");
    assert_eq!(line(&out, "## Last"), "\x1b[31m## Last\x1b[0m\n");
    // the text after the code is Markdown, not code
    assert!(line(&out, "After the block: f() { echo; }").starts_with("\x1b[31m"));
}

#[test]
fn edges() {
    let h = Fake::default();
    let plain = markdown(&h, "# Title\n\ntext only\n").unwrap();
    assert_eq!(
        plain,
        "\x1b[31m# Title\x1b[0m\n\n\x1b[31mtext only\x1b[0m\n"
    );

    // a text with a fence which is not closed is not given as Markdown
    let open = "# Title\n\n```perl\nmy $x; # c\n```\n\n## Middle\n\n```c\nint x;\n";
    let o = markdown(&h, open).unwrap();
    assert_eq!(strip(&o), open);
    assert!(o.ends_with("\n## Middle\n\n```c\nint x;\n"), "{o:?}");

    assert_eq!(markdown(&h, "# Title\n\n~~~\n"), None);
    assert_eq!(markdown(&h, ""), None);

    // front matter which is not closed would take all the text
    let rule = "---\n\ntext\n\n```c\nint x; /* c */\n```\n";
    let r = markdown(&h, rule).unwrap();
    assert_eq!(strip(&r), rule);
    assert!(r.starts_with("---\n\ntext\n\n```c\n\x1b[34m"), "{r:?}");
    // closed, it is Markdown
    let fm = "---\ntitle: x\n---\n\ntext\n";
    assert!(markdown(&h, fm).unwrap().starts_with("\x1b[31m---"));

    // Markdown in a fence of Markdown
    let nested = "````markdown\n# Inner\n\n```c\nint x; /* c */\n```\n````\n";
    let n = markdown(&h, nested).unwrap();
    assert_eq!(strip(&n), nested);
    assert_eq!(
        line(&n, "int x; /* c */"),
        "\x1b[34mint x; /* c */\x1b[0m\n"
    );
    assert_eq!(line(&n, "# Inner"), "\x1b[31m# Inner\x1b[0m\n");

    let wide = "# 見出し\n\n```perl\nmy $x = 'あ'; # い\n```\n";
    assert_eq!(strip(&markdown(&h, wide).unwrap()), wide);

    let crlf = "# Title\r\n\r\n```c\r\nint x; /* c */\r\n```\r\n";
    let c = markdown(&h, crlf).unwrap();
    assert_eq!(strip(&c), crlf);
    assert!(c.contains("\x1b[34mint x; /* c */\x1b[0m\r\n"), "{c:?}");

    // a shorter fence, when the longer one is not closed (the regex of
    // Text::ANSI::Highlight takes it so)
    let short = "````c\nint x;\n```\n# B\n";
    assert_eq!(
        markdown(&h, short).unwrap(),
        "````c\nint x;\n```\n\x1b[31m# B\x1b[0m\n"
    );
}

#[test]
fn pieces_given() {
    let h = Fake::default();
    markdown(&h, "# A\n\n```{.perl .numberLines}\nmy $x;\n```\ntext\n").unwrap();
    let given = h.given.lock().unwrap().clone();
    assert_eq!(
        given,
        [
            ("markdown".to_string(), "# A\n\n".to_string()),
            ("perl".into(), "my $x;\n".into()),
            ("markdown".into(), "\ntext\n".into()),
        ]
    );
}

#[test]
fn files() {
    let h = Fake::default();
    let out = highlight_file(&h, "README.md", "# A\n\n```perl\nprint 1;\n```\n").unwrap();
    assert_eq!(
        out,
        "\x1b[31m# A\x1b[0m\n\n```perl\n\x1b[32mprint 1;\x1b[0m\n```\n"
    );
    assert!(highlight_file(&h, "x.MARKDOWN", "# A\n").is_some());
    assert!(highlight_file(&h, "x.mkd", "# A\n").is_some());
}

/// A highlighter which does not know Markdown colors only the code
struct NoProse(Fake);

impl Highlighter for NoProse {
    fn language(&self, name: &str) -> Option<String> {
        self.0.language(name)
    }
    fn highlight(&self, language: &str, text: &str) -> Option<String> {
        self.0.highlight(language, text)
    }
}

#[test]
fn without_markdown() {
    let h = NoProse(Fake::default());
    assert_eq!(markdown(&h, "# Title\n\ntext only\n"), None);
    let out = markdown(&h, "# A\n```c\nint x;\n```\n").unwrap();
    assert_eq!(out, "# A\n```c\n\x1b[34mint x;\x1b[0m\n```\n");
}

/// The parts of a block of pandoc-embedz (t/07_block.t): the texts of
/// the parts are the text of the block, and each has its language
#[test]
fn embedz_parts() {
    use ansi_cli::highlight::block_parts;
    let parts = |info: &str, text: &str| {
        let p = block_parts(info, text);
        assert_eq!(
            p.iter().map(|(_, t)| *t).collect::<String>(),
            text,
            "{info}"
        );
        p.iter()
            .map(|(l, _)| l.unwrap_or("-").to_string())
            .collect::<Vec<_>>()
    };
    let yaml = "data: a.csv\nwith:\n  n: 1\n";
    let tmpl = "{% for r in data %}\n- {{ r.name }}\n{% endfor %}\n";
    let csv = "name,value\nA,1\n";
    assert_eq!(
        parts("embedz", &format!("---\n{yaml}---\n{tmpl}---\n{csv}")),
        ["-", "yaml", "-", "jinja", "-", "-"]
    );
    assert_eq!(
        parts(
            "embedz",
            &format!("---\nformat: csv\n---\n{tmpl}---\n{csv}")
        ),
        ["-", "yaml", "-", "jinja", "-", "-"]
    );
    assert_eq!(
        parts(
            "{.embedz format=json}",
            &format!("---\n{yaml}---\n{tmpl}---\n[1]\n")
        ),
        ["-", "yaml", "-", "jinja", "-", "json"]
    );
    assert_eq!(
        parts("embedz", &format!("---\n{yaml}---\n{tmpl}")),
        ["-", "yaml", "-", "jinja"]
    );
    assert_eq!(
        parts("embedz", "---\nglobal:\n  a: 1\n---\n"),
        ["-", "yaml", "-"]
    );
    assert_eq!(parts("embedz", &format!("---\n{yaml}")), ["-", "yaml"]);
    assert_eq!(
        parts(
            "{.embedz as=t format=json}",
            &format!("---\n{yaml}---\n[1]\n")
        ),
        ["-", "yaml", "-", "json"]
    );
    assert_eq!(
        parts("embedz", "---\ntemplate: t\nformat: json\n---\n---\n[1]\n"),
        ["-", "yaml", "-", "-", "json"]
    );
    assert_eq!(parts("{.embedz define=棒グラフ}", tmpl), ["jinja"]);
    assert_eq!(parts("{.embedz data=a.csv as=t}", yaml), ["yaml"]);
    assert_eq!(parts("{.embedz data=a.csv template=t}", yaml), ["yaml"]);
    assert_eq!(parts("{.embedz as=t format=toml}", "a = 1\n"), ["toml"]);
    assert_eq!(parts("{.embedz as=t}", csv), ["-"]);
    assert_eq!(parts("{.embedz data=a.csv}", tmpl), ["jinja"]);
    assert_eq!(parts("{.embedz}", tmpl), ["jinja"]);
    assert_eq!(parts("embedz", tmpl), ["jinja"]);
    assert_eq!(parts("embedz", ""), Vec::<String>::new());
    // a block which has no module is one part
    assert_eq!(
        block_parts("{.perl .numberLines}", "my $x;\n"),
        [(Some("perl"), "my $x;\n")]
    );
    assert_eq!(block_parts("", "x\n"), [(Some(""), "x\n")]);
}

#[test]
fn embedz_in_markdown() {
    let h = Fake::default();
    let md = "```embedz\n---\ndata: a.csv\n---\n{{ a }}\n---\nx,y\n```\n";
    let out = markdown(&h, md).unwrap();
    assert_eq!(strip(&out), md);
    assert_eq!(line(&out, "data: a.csv"), "\x1b[35mdata: a.csv\x1b[0m\n");
    assert_eq!(line(&out, "{{ a }}"), "\x1b[36m{{ a }}\x1b[0m\n");
    assert_eq!(line(&out, "x,y"), "x,y\n");
    assert_eq!(line(&out, "---"), "---\n");
}

// the code of a block by the name of its language, as in the fences:
// by the other names, and not with the colors of the background
#[test]
fn code_by_its_name() {
    let h = Fake::default();
    assert_eq!(
        code(&h, "sh", "echo\n").as_deref(),
        Some("\x1b[33mecho\x1b[0m\n")
    );
    assert_eq!(code(&h, "PL", "1\n").as_deref(), Some("\x1b[32m1\x1b[0m\n"));
    for name in ["{.sh}", "{.sh", "sh{x=1}"] {
        assert_eq!(
            code(&h, name, "echo\n").as_deref(),
            Some("\x1b[33mecho\x1b[0m\n"),
            "{name}"
        );
    }
    assert_eq!(code(&h, "nosuch", "x\n"), None);
    assert_eq!(code(&h, "sh", "\x1b[1mx\n"), None);
}
