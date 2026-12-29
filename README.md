# ansi-rs

ANSI 制御列と東アジアの文字を含むテキストを、端末での表示幅で扱うための Rust のライブラリとコマンド。Perl の [Text::ANSI::Fold](https://metacpan.org/pod/Text::ANSI::Fold) 2.4501 と [App::ansifold](https://metacpan.org/pod/App::ansifold) 1.43 と同じ結果を返す（違いは下の表）。

| | 内容 |
|---|---|
| `crates/ansi-text` | 折り返し、表示幅、切り出し、行の連結 |
| `crates/ansi-color` | Term::ANSIColor::Concise の記法の色指定（3.09 とほぼ互換） |
| `crates/ansi-column` | ansicolumn 2.01 の段組、枠、ページ、ラベル |
| `crates/ansi-markdown` | mdee 2.00 の Markdown の整形（段階 0〜2） |
| `crates/ansi-cli` | ac2 と lire のオプション、設定ファイル、ハイライト |
| `bins/af2` | ansifold 1.43 の折り返しのコマンド |
| `bins/ac2` | ansicolumn 2.01 の段組のコマンド（表の形式などを除く） |
| `bins/lire` | nup 2.04 のファイル表示と、mdee 2.00 の Markdown の表示を一つにしたコマンド |

## 作り方

```sh
make                  # コマンドを作る（target/release/ に af2、ac2、lire）
make test             # テスト
make check            # テスト、clippy、rustfmt --check
make install          # ~/.cargo/bin に入れる（PREFIX=/usr/local などで変えられる）
make uninstall        # make install で入れたものを消す
make bench FILE=file  # Perl 版と速さと出力を比べる（bench.sh）
make compare          # Perl 版と出力を並べて見る（compare.sh）
make clean            # 作ったものを消す
```

`make install` は `cargo install --path` で、`$(PREFIX)/bin` に入れる。入れずに使うときは `target/release/lire` のようにパスで呼ぶ。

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

## ansi-color

[Term::ANSIColor::Concise](https://metacpan.org/pod/Term::ANSIColor::Concise) 3.09 の色指定を読み、端末の制御列を作る。

```rust
use ansi_color::{Config, Painter, ansi_code};

let cfg = Config::default();
assert_eq!(ansi_code("R/W", &cfg)?, "\x1b[31;47m");
assert_eq!(ansi_code("<gray>", &cfg)?, "\x1b[38;5;250m");
let painter = Painter::new("DR", &cfg)?;
assert_eq!(painter.paint("a\nb"), "\x1b[1;31ma\x1b[m\n\x1b[1;31mb\x1b[m");
# Ok::<(), ansi_color::SpecError>(())
```

- 読める指定: 16 色、`000`〜`555`、`L00`〜`L25`、`RRGGBB`、`#RGB` など、`(r,g,b)`、`hsl()` `lch()` `lab()`、`<色名>`（X11 の色名）、修飾子（`<red>+l10`、`=y50` など）、効果、`E`、`{CUP(1,2)}` などの制御列、`V:`。
- 設定は `Config` の値で渡す。`Config::from_env` は Concise と同じ環境変数（`ANSICOLOR_RGB24`、`COLORTERM`、`NO_COLOR` など）を読む。大域の状態はなく、ライブラリが自分で環境変数を読むことはない。
- `Painter` は、文字列中の reset の後で色を付け直し、背景色があるときは reset の後に EL を付ける（`no_reset_el` で止める）。
- 色空間と修飾子の計算は Graphics::ColorObject の式を移したもの。Concise の記録とは、24bit で各成分の差が 1 以内、256 色では同じ番号になる。
- feature `anstyle` で `to_anstyle` が使える。anstyle の型で表せない指定（`E`、制御列、`~` の効果など）は `None` になる。
- Perl 版との違いは、親リポジトリの `.superpowers/specs/2026-12-23-stage2-nup-design.md` の §9 にある。

## ansi-column

ansicolumn の段組（文書モード、枠、ページ、ラベル、並列表示）を描く。割り付け（`layout`）と描画（`render_all`、`render_page`）の 2 段に分かれる。

```rust
use ansi_column::{Border, Document, Fillup, LineStyle, Settings, layout};

let s = Settings {
    width: 30,
    panes: Some(2),
    widen: true,
    height: 4,
    border: Some(Border::parse("box")?),
    fillup: Fillup::Pane,
    linestyle: LineStyle::Wrap,
    ..Settings::default()
};
let doc = Document::new("a.txt", "one\ntwo\nthree\n", true);
let out = layout(vec![doc], &s)?.render_all(&s);
assert_eq!(out.lines().nth(1), Some("│ one         ││ three       │"));
# Ok::<(), ansi_column::ColumnError>(())
```

- 設定は `Settings` の値で渡す。ansicolumn の `-D` や `-P` は、それが決める値（`height`、`linestyle` など）にして渡す。端末、環境変数、標準入出力には触らない。
- 枠のスタイルは ansicolumn の `Border.pm` から生成した 75 種。`STYLE:DRAW:BLANK` と `+` の合成も読む。
- `render_page` は段ごとに表示の開始位置（`Window`）を受ける。段を別々にスクロールするページャのため。

## af2

```sh
cargo run --release -p af2 -- -sw72 file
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
| 不正な UTF-8 | U+FFFD に置き換える |
| `--prefix` の幅が行幅以上 | エラーで終わる（Perl 版は止まらないことがある） |

## ac2

ansicolumn の段組、ページ、枠、並列表示を行う。表の形式（`-t` など）、`-x`、`--intact`、`--pane-osc` などは「not supported」で終わる。

```sh
cargo run --release -p ac2 -- -DBP -C2 file
cargo run --release -p ac2 -- --highlight=sky:pygments file.rs
```

ansicolumn と同じく、`~/.config/ansicolumn/ansicolumnrc`（なければ `~/.ansicolumnrc`）の `option` の行と、App::ansicolumn::default の `--white-board` などを読む。`define` などほかの行は読まない（`--debug` で一覧を出す）。`GETOPTEX_NO_USER_SETTINGS=1` で読まない。`--highlight` は `skylighting` コマンドで色を付ける。Markdown のファイルは Text::ANSI::Highlight と同じく、地の文を Markdown として、フェンスの中をその言語で（pandoc-embedz のブロックは YAML とテンプレートなどに分けて）色付けする。

## lire

nup のファイル表示と mdee の Markdown の表示を一つにしたコマンド（名前はフランス語の「読む」で、/liʁ/。日本語ではリール、英語では "lee" と読めばよい）。段数を端末の幅から決め、ページャ（デフォルトは `less --file-size`。nup と違い `-F` を付けないので、短い出力でも less の画面になる）に渡す。less のときは、nup と同じく less の版を見て `--align-record` などを足し、`LESSKEY_CONTENT` にキー（`j` `k` `d` `u` でページ単位の移動、`-L` では横の移動）を足す。`LIRE_LESSKEY` は nup の `NUP_LESSKEY` と同じく `-L` のキーを置き換え、設定すると縦のページのキーは足さない。

```sh
cargo run --release -p lire -- file ...
man ls | cargo run --release -p lire --
cargo run --release -p lire -- -e ls -l     # コマンドの出力を見る
```

引数はいつもファイルで、コマンドを実行するのは `-e` を付けたときだけ（`-e` のあとはコマンドとその引数）。`LIRE_OPTS` と `~/.config/lire/lirerc`（なければ `~/.lirerc`）を読み、`--ac ... --` の間は ansicolumn のオプションとして渡す。ansicolumn の設定ファイル（ansicolumnrc）は読まない（nup と違う。組み込みの `--white-board` などは使える）。ハイライトと `-A`（1 段しか入らないときはページ形式をやめる。nup ではデフォルトで無効）はデフォルトで有効で、`--no-auto-paginate` で無効になる。

名前が `.md`、`.markdown`、`.mkd`、`.mdown` のファイルは Markdown として mdee と同じに整形する（`--markdown`、`--no-markdown` で決められる。標準入力はプレーンテキスト）。`--level` で段階を選ぶ：0 はそのまま、1 は色だけ、2 は整形（デフォルト）。less の中では ESC 0、ESC 1、ESC 2 で段階を変え、同じところを描き直す（`|` の命令で画面の位置を数えて less を終わらせ、描き直してから起動し直す。`LESSSECURE` では効かず、横の位置を取り戻せない `-L` ではキーを足さない）。`-s`（`--style`）で nup の形（デフォルト）、`pager`、`cat`、`filter`、`raw` を選ぶ。mdee のオプション（`--fold`、`--refill`、`--table-style`、`--keep`、`--show` など）を受け付け、`--cm` は小文字のラベル（`h1` など）が Markdown、大文字（`TEXT`、`BORDER`）が段組の色になる。テーマ（`-t`）、`--config`、`--textconv`、PDF の出力、`--geometry` などは「not supported」で終わる。

mdee と同じくデフォルトで（`--image`。`--image=png,gif` のように型を選べ、`--no-image` で消す）、Markdown の行が画像（`![alt](path)` か `<img src=...>` だけの行）のとき、その下に画像を描く。kitty の画像のプロトコルの Unicode placeholder を使うので、herdr、Ghostty、iTerm2 3.7.3 以上、kitty と、ページャは less 715 以上（tecolicom/tap/less を前提にする）か無しのときだけ描き、ファイルへの出力（`-o`、リダイレクト）や段階 0 では描かない。端末は、出力が端末なら問い合わせ（名前と版、画像を受け取るか、ファイルを読むか）の答えで、答えがなければ環境変数で見分ける。画像は文字の中に入れて渡す。ファイルを読む端末にはパス（`--image-inline=file`）、ほかと herdr にはデータ（`--image-inline=data`）。tmux の中では、外の端末を tmux に聞き、画像を less を起こす前に一度だけ tmux の passthrough に包んで送る（less 632 以上）。そのあいだペインの `allow-passthrough` を `on` にし、終わると元に戻す。画像の行は一つの段から出ない。見つからない画像の名前は `image_missing`（デフォルトは `RI`）の色になる。mermaid、SVG、URL の画像はまだ扱わない。

ac2 と lire の、Perl 版との違いは設計書（`../.superpowers/specs/2026-12-23-stage2-nup-design.md` §9）の表にある。`./compare.sh` は nup と lire、ansicolumn と ac2 を 20 の例で走らせ、出力を並べて見せる（ユーザーの設定を読む。`-q` で同じかどうかだけ）。

## テスト

```sh
cargo test --workspace                          # 単体テストと適合テスト
cargo test -p ansi-color --features anstyle     # anstyle への変換も
cargo test --release -p ansi-text -- --ignored  # 長い行の速さ
./bench.sh file                                 # Perl 版と、速さと出力を比べる
./compare.sh                                    # nup と lire、ansicolumn と ac2 の出力を並べる
```

適合テストは、Perl 版の入出力の記録と 1 バイトずつ比べる。記録（`data/lib.jsonl`、`data/color.jsonl` など）は環境変数 `ANSI_CONFORMANCE_DIR` の場所から読み、デフォルトは `../conformance`。記録がないときは飛ばすが、`ANSI_CONFORMANCE_REQUIRED=1` なら失敗する。

## 速さ

2.7MB の日英混じりの Markdown（2026-12-22、手元の Mac、5 回の中央値）:

| | Perl 版 | ansi-rs | |
|---|---|---|---|
| `af2 -w72` | 1340 ms | 38 ms | 36 倍 |
| `af2 -sw72` | 1726 ms | 41 ms | 42 倍 |

2.7MB の日英混じりの Markdown（ANSI-Tools の `.md` を合わせたもの、2026-12-24、手元の Mac、`./bench.sh`、5 回の中央値。lire は先頭 5 行で 10 回の中央値）:

| | Perl 版 | ansi-rs | |
|---|---|---|---|
| `af2 -w72` | 891 ms | 27 ms | 33 倍 |
| `af2 -sw72` | 1218 ms | 30 ms | 41 倍 |
| `ac2 -DBP -w160 -C2` | 2977 ms | 106 ms | 28 倍 |
| `lire --no-pager --no-highlight`（5 行） | 182 ms | 3.8 ms | 48 倍 |
