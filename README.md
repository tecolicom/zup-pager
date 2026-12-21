# ansi-rs

ANSI 制御列と東アジアの文字を含むテキストを、端末での表示幅で扱うための Rust のライブラリとコマンド。Perl の [Text::ANSI::Fold](https://metacpan.org/pod/Text::ANSI::Fold) 2.45 と [App::ansifold](https://metacpan.org/pod/App::ansifold) 1.43 と同じ結果を返す（違いは下の表）。

| | 内容 |
|---|---|
| `crates/ansi-text` | 折り返し、表示幅、切り出し、行の連結 |
| `bins/ansifold` | 折り返しのコマンド |

## ライブラリ

```rust
use ansi_text::{Boundary, FoldOptions, Folder, Linebreak, Width};

let folder = Folder::new(FoldOptions {
    boundary: Boundary::Word,
    linebreak: Linebreak { runin: true, runout: true },
    trim: true,
    ..FoldOptions::new(Width::Columns(12))
})?;
let lines: Vec<String> = folder
    .chops("\x1b[31mThe quick\x1b[m 茶色の「狐」")
    .map(|line| line.map(|l| l.text))
    .collect::<Result<_, _>>()?;
assert_eq!(lines, ["\x1b[31mThe quick\x1b[m 茶", "色の「狐」"]);
# Ok::<(), ansi_text::FoldError>(())
```

- 設定は値として渡す。大域の設定はなく、端末、環境変数、標準入出力には触らない。
- 色とリンク（OSC 8）は行ごとに閉じ、次の行で開き直す。
- 入力の内容で panic しない。幅に `prefix` しか入らないときは `FoldError::NoProgress` を返す。
- 文字幅は Unicode 17.0。Perl 版に合わせ、`❤️`（U+2764 U+FE0F）などは 1 と数える。

## ansifold

```sh
cargo run --release -p ansifold -- -sw72 file
```

Perl 版との違い:

| 項目 | このコマンド |
|---|---|
| `~/.ansifoldrc`、`-M` | ない |
| `--debug`、`--run` | ない |
| `--autoindent` | 正規表現は `fancy-regex` のもの。先読み、名前付きの組、`\h` は使える。後方参照、`\K`、`\N`、再帰、埋め込みのコード、`[:cntrl:]` などはエラー |
| `--separate` | `\n` `\r` `\t` `\0` `\\` `\xHH` だけを解釈する |
| `--tabhead`、`--splitwide` などの文字名 | 文字そのものか `U+XXXX` で指定する |
| `--width` の `=` 式 | 数値と `+ - * /` だけ |
| `--discard` | EL、OSC、CONTROL 以外はエラー（Perl 版は無視する） |
| `--padchar`、`--lefthalf` など | 1 文字だけ。Perl 版は長い文字列も受け取る |
| 結合文字の付いた文字の重ね打ち、`ESC[?1m` | 処理する（Perl 版は例外で終わることがある） |
| `ESC[３m` のような全角数字の制御列 | 文字として扱う（Perl 版は色とみなす） |
| 不正な UTF-8 | U+FFFD に置き換える |
| `--prefix` の幅が行幅以上 | エラーで終わる（Perl 版は止まらないことがある） |

## テスト

```sh
cargo test --workspace                          # 単体テストと適合テスト
cargo test --release -p ansi-text -- --ignored  # 長い行の速さ
./bench.sh file                                 # Perl 版と、速さと出力を比べる
```

適合テストは、Perl 版の入出力の記録と 1 バイトずつ比べる。記録は環境変数 `ANSI_CONFORMANCE_DIR` の場所から読み、デフォルトは `../conformance`。記録がないときは飛ばすが、`ANSI_CONFORMANCE_REQUIRED=1` なら失敗する。

## 速さ

2.7MB の日英混じりの Markdown（2026-12-22、手元の Mac、5 回の中央値）:

| | Perl 版 | ansi-rs | |
|---|---|---|---|
| `ansifold -w72` | 1340 ms | 38 ms | 36 倍 |
| `ansifold -sw72` | 1726 ms | 41 ms | 42 倍 |
