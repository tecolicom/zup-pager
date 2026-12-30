//! The blocks and spans of the source that the parse gives

use ansitext_markdown::{BlockKind, Document, ParseOptions, Role};

fn texts(doc: &Document, role: Role) -> Vec<&str> {
    doc.spans()
        .iter()
        .filter(|s| s.role == role)
        .map(|s| &doc.text()[s.range.clone()])
        .collect()
}

fn parse(text: &str) -> Document {
    Document::parse(text, &ParseOptions::default())
}

#[test]
fn heading() {
    let d = parse("# Title\n\n### Sub\n");
    assert_eq!(texts(&d, Role::H1), ["# Title"]);
    assert_eq!(texts(&d, Role::H3), ["### Sub"]);
    assert_eq!(d.blocks()[0].kind, BlockKind::Heading(1));
    assert_eq!(d.blocks()[0].lines, 0..1);
}

#[test]
fn emphasis_marks() {
    let d = parse("a **b** _c_ ~~d~~\n");
    assert_eq!(texts(&d, Role::Bold), ["**b**"]);
    assert_eq!(texts(&d, Role::BoldMark), ["**", "**"]);
    assert_eq!(texts(&d, Role::Italic), ["_c_"]);
    assert_eq!(texts(&d, Role::ItalicMark), ["_", "_"]);
    assert_eq!(texts(&d, Role::Strike), ["~~d~~"]);
    assert_eq!(texts(&d, Role::StrikeMark), ["~~", "~~"]);
}

#[test]
fn inline_code() {
    let d = parse("x `y` z ``a`b``\n");
    assert_eq!(texts(&d, Role::CodeInline), ["y", "a`b"]);
    assert_eq!(texts(&d, Role::CodeTick), ["`", "`", "``", "``"]);
}

#[test]
fn link() {
    let d = parse("[t](http://x) and ![i](p.png)\n");
    assert_eq!(texts(&d, Role::Link), ["[t](http://x)"]);
    // the image has them too
    assert_eq!(texts(&d, Role::LinkMark), ["[", "]", "[", "]"]);
    assert_eq!(texts(&d, Role::LinkUrl), ["(http://x)", "(p.png)"]);
    assert_eq!(d.link_url(d.spans()[0].range.start), Some("http://x"));
    assert_eq!(texts(&d, Role::Image), ["![i](p.png)"]);
}

#[test]
fn table_block() {
    let d = parse("|a|b|\n|-|-|\n|1|22|\n");
    assert_eq!(d.blocks()[0].kind, BlockKind::Table);
    assert_eq!(d.blocks()[0].lines, 0..3);
}

#[test]
fn br() {
    let d = parse("a<br>b<br/>c\n");
    assert_eq!(texts(&d, Role::BrMark), ["<br>", "<br/>"]);
}

#[test]
fn front_matter() {
    let d = parse("---\nx: 1\n---\n# T\n");
    assert_eq!(d.blocks()[0].kind, BlockKind::FrontMatter);
    assert_eq!(d.blocks()[0].lines, 0..3);
    assert_eq!(texts(&d, Role::MetaMark), ["---", "---"]);
    assert_eq!(texts(&d, Role::MetaBlock), ["x: 1"]);
}

#[test]
fn code_block() {
    let d = parse("```perl\nprint 1;\n```\n");
    assert_eq!(
        d.blocks()[0].kind,
        BlockKind::CodeBlock {
            info: "perl".into()
        }
    );
    assert_eq!(texts(&d, Role::CodeMark), ["```", "```"]);
    assert_eq!(texts(&d, Role::CodeInfo), ["perl"]);
    assert_eq!(texts(&d, Role::CodeBlock), ["print 1;"]);
}

#[test]
fn quote_and_rule() {
    let d = parse("> a\n> > b\n\n---\n");
    // the marks of the nested quotes are one, with the spaces after
    // them, as md.pm colors (?:>\h?)+
    assert_eq!(texts(&d, Role::Blockquote), ["> ", "> > "]);
    assert_eq!(texts(&d, Role::HorizontalRule), ["---"]);
}

#[test]
fn escape_and_comment() {
    let d = parse("a \\* b\n\n<!-- c -->\n");
    assert_eq!(texts(&d, Role::Escape), ["\\"]);
    assert_eq!(texts(&d, Role::Comment), ["<!-- c -->"]);
}

#[test]
fn japanese_positions() {
    let d = parse("**日本語**の文と`コード`\n");
    assert_eq!(texts(&d, Role::Bold), ["**日本語**"]);
    assert_eq!(texts(&d, Role::CodeInline), ["コード"]);
}

#[test]
fn inside_list_and_quote() {
    let d = parse("- a **b**\n  > c `d`\n");
    assert_eq!(texts(&d, Role::Bold), ["**b**"]);
    assert_eq!(texts(&d, Role::CodeInline), ["d"]);
}

#[test]
fn labels() {
    assert_eq!(Role::H1.label(), "h1");
    assert_eq!(Role::EmphasisMark.label(), "emphasis_mark");
    assert_eq!(Role::CodeTick.label(), "code_tick");
}

#[test]
fn image_marks() {
    let d = parse("![i](p.png)\n");
    assert_eq!(texts(&d, Role::Image), ["![i](p.png)"]);
    assert_eq!(texts(&d, Role::LinkMark), ["[", "]"]);
    assert_eq!(texts(&d, Role::LinkUrl), ["(p.png)"]);
    assert_eq!(d.link_url(0), Some("p.png"));
}

#[test]
fn code_span_spaces() {
    let d = parse("`` ` `` and ` ` \n");
    assert_eq!(texts(&d, Role::CodeInline), ["`", " "]);
    assert_eq!(texts(&d, Role::CodeTick), ["`` ", " ``", "`", "`"]);
}

#[test]
fn code_block_in_containers() {
    // the marks of the quote and the indent of the item are not code
    for text in [
        "> ```perl\n> print 1;\n> ```\n",
        "- ```perl\n  print 1;\n  ```\n",
    ] {
        let d = parse(text);
        assert_eq!(texts(&d, Role::CodeMark), ["```", "```"], "{text:?}");
        assert_eq!(texts(&d, Role::CodeInfo), ["perl"], "{text:?}");
        assert_eq!(texts(&d, Role::CodeBlock), ["print 1;"], "{text:?}");
    }
}
