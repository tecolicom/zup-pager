# zup-pager の開発

このリポジトリを直す人のための文書。使い方は [README](../README.md) と [マニュアル](zup.1.md) にある。

zup は、Perl の [App::nup](https://metacpan.org/pod/App::nup) 2.08 と [App::mdee](https://metacpan.org/pod/App::mdee) 2.00 の表示を一つにしたコマンド。土台のライブラリは、[Text::ANSI::Fold](https://metacpan.org/pod/Text::ANSI::Fold) 2.47（のあとの `8780815` まで）、[App::ansifold](https://metacpan.org/pod/App::ansifold) 1.43、[App::ansicolumn](https://metacpan.org/pod/App::ansicolumn) 2.04 と同じ結果を返す（違いは「Perl 版との違い」）。

| | 内容 |
|---|---|
| `crates/ansitext` | 折り返し、表示幅、切り出し、行の連結 |
| `crates/ansitext-color` | Term::ANSIColor::Concise の記法の色指定（3.09 とほぼ互換） |
| `crates/ansitext-column` | ansicolumn 2.04 の段組、枠、ページ、ラベル |
| `crates/ansitext-markdown` | mdee 2.00 の Markdown の整形（段階 0〜2） |
| `crates/ansitext-highlight` | ファイルと Markdown のコードの色付け。内蔵の irosashi と、skylighting |
| `crates/getopt-ex` | Getopt::Long の形のオプション、Getopt::EX の設定ファイルと RPN |
| `crates/ansitext-image` | 端末の画像（kitty の画像のプロトコルの Unicode placeholder）、端末への問い合わせ、tmux |
| `bins/ansitext-tools` | `atcolumn`（ansicolumn 2.04 の段組）と `atfold`（ansifold 1.43 の折り返し）のコマンドと、ansicolumn のオプションを読むライブラリ |
| `bins/zup-pager` | `zup`。nup 2.08 のファイル表示と、mdee 2.00 の Markdown の表示を一つにしたコマンド |

## 作り方

```sh
make                  # コマンドを作る（target/release/ に atcolumn、atfold、zup）
make test             # テスト
make check            # テスト、clippy、rustfmt --check
make install          # ~/.cargo/bin に入れる（PREFIX=/usr/local などで変えられる）
make uninstall        # make install で入れたものを消す
make bench FILE=file  # Perl 版と速さと出力を比べる（bench.sh）
make compare          # Perl 版と出力を並べて見る（compare.sh）
make man              # docs/zup.1 を docs/zup.1.md から作る（pandoc が要る）
make licenses         # THIRD-PARTY-LICENSES を作る（cargo-about が要る）
make clean            # 作ったものを消す
```

`make install` は `cargo install --path` で、`$(PREFIX)/bin` に入れる。入れずに使うときは `target/release/zup` のようにパスで呼ぶ。

## 構成

### 依存の関係

```text
ansitext            ← 文字の幅、折り返し（ほかの多くの土台）
ansitext-color      ← 色の指定
ansitext-column     ← 段組、枠、ページ、ラベル、表（ansitext、ansitext-color）
ansitext-highlight  ← コードの色付け（ansitext-color）
ansitext-image      ← 画像（ほかの crate に依存しない）
ansitext-markdown   ← Markdown の整形（ansitext、ansitext-color、ansitext-column、ansitext-image）
getopt-ex           ← オプション、設定ファイル、RPN（ほかの crate に依存しない）

ansitext-tools      ← atcolumn、atfold、ansicolumn のオプション
                      （ansitext、ansitext-color、ansitext-column、ansitext-highlight、getopt-ex）
zup-pager           ← zup（上の全部）
```

外の crate は、comrak（Markdown の解析）、irosashi（コードの色付け）、image（画像の読み書き）、
unicode-segmentation、fancy-regex、terminal_size、libc。

### 各部分

| 部分 | 中身 |
|---|---|
| ansitext | `fold`（折り返し）、`kinsoku`（禁則と単語）、`indent`、`unfold`（行の連結）、`substr`（切り出し）、`width`、`seq`（制御列）。`tables.rs` は文字の幅と性質の表で、`conformance/bin/gen-tables.pl` が作る（手で直さない） |
| ansitext-color | `spec`（記法の字句解析）、`numbers`、`paint`、`rgb`、`space`（色空間と変換）、`names`（色の名前の表）、`anstyle`（feature） |
| ansitext-column | `layout`（段への割り付け）、`render`（枠とラベルを付けて描く）、`stream`（数行ずつ組む）、`styles` と `border`（枠の定義）、`label`、`table`（`-t`）、`document`、`settings` |
| ansitext-highlight | `irosashi`（内蔵の色付け）、`grammars`（文法の表。`build.rs` が圧縮して埋め込む）、`lib`（skylighting、言語の判別、Markdown のコード）。`themes` に色の組（`.json` が irosashi、`.theme` が skylighting） |
| getopt-ex | `getopt`（Getopt::Long の読み方）、`rc`（Getopt::EX の設定ファイル）、`rpn` |
| ansitext-markdown | `parse`（comrak の解析を元の位置に）、`role`、`inline`（色を元の文に付ける）、`render`（段階ごとの描画）、`table`、`refill`、`fold`、`keep`（段に一緒に入れるもの）、`image`（画像の行）、`colormap`、`settings` |
| ansitext-image | `lib`（画像を placeholder の行にする）、`probe`（端末への問い合わせ）、`terminal`（描ける端末か）、`tmux`（passthrough）、`send`（送り方とキャッシュ）、`diacritics` |
| ansitext-tools | `column_opts`（ansicolumn のオプション → ansitext-column の設定）、`table`、`output`、`term`。コマンドは `src/bin/` の `atcolumn` と `atfold`（`args`、`widths`（幅の並びと RPN）、`run`） |
| zup-pager | 下を見よ |

### 色付けの文法

`crates/ansitext-highlight/grammars` の文法は、`update-grammars.pl` が [tm-grammars](https://github.com/shikijs/textmate-grammars-themes) から取ってくる。手で直さない。

- 言語を足すときは、スクリプトの `@GRAMMARS` に名前を書いて動かす。MIT、Apache-2.0、BSD、ISC、TextMate の bundle の許諾文のほかは、止まる。GPL などの文法は、バイナリに入れて配るので入れない。
- 出どころ、ライセンス、ハッシュは `SOURCES.tsv`、ライセンスの文は `LICENSES.txt` に書かれる。足したら `make licenses` で `THIRD-PARTY-LICENSES` も作り直す。
- 自分で直すところは `patches/NAME.patch` に置く。今は `perl` だけ（正規表現の中のコメントと、数）。
- ファイルの拡張子と文法の名前の対応は、`src/irosashi.rs` の `NAMES`。
- `themes/ajisai.json` と `hydrangea.json` は、規則が同じで色だけが違う。片方を直したら、もう片方も直す（試験が比べる）。

### zup の流れ

`bins/zup-pager/src/main.rs` の `run()` が、次の順に進める。

1. 引数を読む（`args`）。`-e` のコマンドは読まずに分け、残りを zuprc で展開する（getopt-ex の `rc`）。
2. 配置とページャを決める（`geometry`）。段の数、ページの高さ、ansicolumn に渡すオプション、ページャのコマンド。less の版は `pager` が調べる。
3. 標準入力と `-e` は、流せる配置なら始めの 1 秒を読み、終わらなければ流す（`stream`、ansitext-column の `stream`）。
4. ファイルを読み、Markdown なら整形する（`markdown`、ansitext-markdown）。画像を出すかは `image` が決め、端末と tmux に問い合わせる（ansitext-image）。
5. 段に組んで（ansitext-column）、ページャに渡す（`pager`）。nup の段階の切り替えでは、ページャを起こし直す。`position` は、切り替えの前後で同じ場所を見せるための印。

nup の形でない表示（`--style`）は `show()` が受け持つ。

試験は、単体試験が各ソースの `#[cfg(test)]` に、結合試験と Perl 版との適合テストが
各 crate とコマンドの `tests/` にある（動かし方は「テスト」）。

## ライブラリ

```rust
use ansitext::{Boundary, FoldOptions, Folder, Linebreak, Width};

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
# Ok::<(), ansitext::FoldError>(())
```

- 設定は値として渡す。大域の設定はなく、端末、環境変数、標準入出力には触らない。
- 色とリンク（OSC 8）は行ごとに閉じ、次の行で開き直す。
- 入力の内容で panic しない。幅に `prefix` しか入らないときは `FoldError::NoProgress` を返す。
- 文字幅は Unicode 17.0。Perl 版に合わせ、`❤️`（U+2764 U+FE0F）などは 1 と数える。

## ansitext-color

[Term::ANSIColor::Concise](https://metacpan.org/pod/Term::ANSIColor::Concise) 3.09 の色指定を読み、端末の制御列を作る。

```rust
use ansitext_color::{Config, Painter, ansi_code};

let cfg = Config::default();
assert_eq!(ansi_code("R/W", &cfg)?, "\x1b[31;47m");
assert_eq!(ansi_code("<gray>", &cfg)?, "\x1b[38;5;250m");
let painter = Painter::new("DR", &cfg)?;
assert_eq!(painter.paint("a\nb"), "\x1b[1;31ma\x1b[m\n\x1b[1;31mb\x1b[m");
# Ok::<(), ansitext_color::SpecError>(())
```

- 読める指定: 16 色、`000`〜`555`、`L00`〜`L25`、`RRGGBB`、`#RGB` など、`(r,g,b)`、`hsl()` `lch()` `lab()`、`<色名>`（X11 の色名）、修飾子（`<red>+l10`、`=y50` など）、効果、`E`、`{CUP(1,2)}` などの制御列、`V:`。
- 設定は `Config` の値で渡す。`Config::from_env` は Concise と同じ環境変数（`ANSICOLOR_RGB24`、`COLORTERM`、`NO_COLOR` など）を読む。大域の状態はなく、ライブラリが自分で環境変数を読むことはない。
- `Painter` は、文字列中の reset の後で色を付け直し、背景色があるときは reset の後に EL を付ける（`no_reset_el` で止める）。
- 色空間と修飾子の計算は Graphics::ColorObject の式を移したもの。Concise の記録とは、24bit で各成分の差が 1 以内、256 色では同じ番号になる。
- feature `anstyle` で `to_anstyle` が使える。anstyle の型で表せない指定（`E`、制御列、`~` の効果など）は `None` になる。
- Perl 版との違いは「Perl 版との違い」にある。

## ansitext-column

ansicolumn の段組（文書モード、枠、ページ、ラベル、並列表示）を描く。割り付け（`layout`）と描画（`render_all`、`render_page`）の 2 段に分かれる。

```rust
use ansitext_column::{Border, Document, Fillup, LineStyle, Settings, layout};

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
# Ok::<(), ansitext_column::ColumnError>(())
```

- 設定は `Settings` の値で渡す。ansicolumn の `-D` や `-P` は、それが決める値（`height`、`linestyle` など）にして渡す。端末、環境変数、標準入出力には触らない。
- 枠のスタイルは ansicolumn の `Border.pm` から生成した 75 種。`STYLE:DRAW:BLANK` と `+` の合成も読む。
- `render_page` は段ごとに表示の開始位置（`Window`）を受ける。段を別々にスクロールするページャのため。

## atfold

```sh
cargo run --release -p ansitext-tools --bin atfold -- -sw72 file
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

## atcolumn

ansicolumn の段組、表（`-t`）、ページ、枠、並列表示を行う。`-x`、`--pane-osc` などは「not supported」で終わる。

```sh
cargo run --release -p ansitext-tools --bin atcolumn -- -DBP -C2 file
cargo run --release -p ansitext-tools --bin atcolumn -- --highlight=sky:pygments file.rs
```

ansicolumn と同じく、`~/.config/ansicolumn/ansicolumnrc`（なければ `~/.ansicolumnrc`）の `option` の行と、App::ansicolumn::default の `--white-board` などを読む。`define` などほかの行は読まない（`--debug` で一覧を出す）。`GETOPTEX_NO_USER_SETTINGS=1` で読まない。`--highlight` は `skylighting` コマンドで色を付ける。Markdown のファイルは Text::ANSI::Highlight と同じく、地の文を Markdown として、フェンスの中をその言語で（pandoc-embedz のブロックは YAML とテンプレートなどに分けて）色付けする。

## zup

nup のファイル表示と mdee の Markdown の表示を一つにしたコマンド（名前は「z-up pager」で、n-up の nup の次に来るもの。パッケージの名前は zup-pager）。段数を端末の幅から決め、ページャ（デフォルトは `less --file-size`。nup と違い `-F` を付けないので、短い出力でも less の画面になる）に渡す。less のときは、nup と同じく less の版を見て `--align-record` などを足し、`LESSKEY_CONTENT` にキー（`j` `k` `d` `u` でページ単位の移動、`-L` と `-V` では横の移動）を足す。`-L` はファイルごとに 1 行、`-V` はファイルごとに 1 列にし、`-V --paginate` は列をページに分ける（nup 2.08 と同じ）。`ZUP_LESSKEY` は nup の `NUP_LESSKEY` と同じく `-L` のキーを置き換え、設定すると縦のページのキーは足さない。

```sh
cargo run --release -p zup-pager -- file ...
man ls | cargo run --release -p zup-pager --
cargo run --release -p zup-pager -- -e ls -l     # コマンドの出力を見る
```

引数はいつもファイルで、コマンドを実行するのは `-e` を付けたときだけ（`-e` のあとはコマンドとその引数）。`ZUP_OPTS` と `~/.config/zup/zuprc`（なければ `~/.zuprc`）を読み、`--ac ... --` の間は ansicolumn のオプションとして渡す。ansicolumn の設定ファイル（ansicolumnrc）は読まない（nup と違う。組み込みの `--white-board` などは使える）。ハイライトと `-A`（1 段しか入らないときはページ形式をやめる。nup ではデフォルトで無効）はデフォルトで有効で、`--no-auto-paginate` で無効になる。

名前が `.md`、`.markdown`、`.mkd`、`.mdown` のファイルは Markdown として mdee と同じに整形する（`--markdown`、`--no-markdown` で決められる。標準入力はプレーンテキスト）。`--level` で段階を選ぶ：0 はそのまま、1 は色だけ、2 は整形（デフォルト）。less の中では ESC 0、ESC 1、ESC 2 で段階を変え、同じところを描き直す（`|` の命令で画面の位置を数えて less を終わらせ、描き直してから起動し直す。`LESSSECURE` では効かず、横の位置を取り戻せない `-L` ではキーを足さない）。`-s`（`--style`）で nup の形（デフォルト）、`pager`、`cat`、`filter`、`raw` を選ぶ。mdee のオプション（`--fold`、`--refill`、`--table-style`、`--keep`、`--show` など）を受け付け、`--cm` は小文字のラベル（`h1` など）が Markdown、大文字（`TEXT`、`BORDER`）が段組の色になる。テーマ（`-t`）、`--config`、`--textconv`、PDF の出力などは「not supported」で終わる。

mdee と同じくデフォルトで（`--image`。`--image=png,gif` のように型を選べ、`--no-image` で消す）、Markdown の行が画像（`![alt](path)` か `<img src=...>` だけの行）のとき、その下に画像を描く。kitty の画像のプロトコルの Unicode placeholder を使うので、herdr、Ghostty、iTerm2 3.7.3 以上、kitty と、ページャは less 715 以上（tecolicom/tap/less を前提にする）か無しのときだけ描き、ファイルへの出力（`-o`、リダイレクト）や段階 0 では描かない。端末は、出力が端末なら問い合わせ（名前と版、画像を受け取るか、ファイルを読むか）の答えで、答えがなければ環境変数で見分ける。画像は文字の中に入れて渡す。ファイルを読む端末にはパス（`--image-inline=file`）、ほかと herdr にはデータ（`--image-inline=data`）。tmux の中では、外の端末を tmux に聞き、画像を less を起こす前に一度だけ tmux の passthrough に包んで送る（less 632 以上）。そのあいだペインの `allow-passthrough` を `on` にし、終わると元に戻す。画像の行は一つの段から出ない。見つからない画像の名前は `image_missing`（デフォルトは `RI`）の色になる。mermaid、SVG、URL の画像はまだ扱わない。

そうしている理由:

- デフォルトのページャに `-F` を付けないのは、文の長さで振る舞いを変えないため。短い出力でも less の画面になり、検索できる。`--file-size`（less 590 以降）は `+Gg` と同じく、表示の前に入力を全部読んでパーセントを出せるようにする。
- 届いた分から見せるとき（標準入力と `-e` のプレーンテキスト）は `--file-size` を付けない。`--time-file-size` は、止まった入力の待ちを打ち切らないので使わない。
- 入力が始めの 1 秒で終わればファイルと同じに見せるのは、行の数が画面のちょうど倍数のとき、最後に空のページを出さないため。パイプから読む less は、次を読もうとするまで入力の終わりを知らない。1 秒より遅い入力では、空のページが出ることがある。
- ページャが `less -F` のとき、埋まっていないページのあとを空の行で埋めるのは、`less -F` が 1 画面そろうまで何も出さないため。
- `-L` と、2 つ以上のファイルの `-V` で段階を変えるキーを足さないのは、横の位置を取り戻せないため。

`./compare.sh` は nup と zup、ansicolumn と atcolumn を 36 の例で走らせ、出力を並べて見せる（ユーザーの設定を読む。`-q` で同じかどうかだけ）。

## Perl 版との違い

記録と比べて分かる違いと、その理由。`atfold` の違いは「atfold」の表と、[conformance/divergence.md](../conformance/divergence.md) にある。

| 項目 | Perl 版 | Rust 版 |
|---|---|---|
| 色: 1 成分が 3 桁以上の hex（`#123412341234`） | 小数のままの値を SGR に書く | 整数に切り捨てる |
| 色: 小数や負の数を含む 10 進の指定（`(1.5,2,3)`）、`hsl()` などの小数 | 小数点の前後を別の数として読む | エラー |
| 色: `hsl()` の負の数 | `-` を落として読む | 色相は負の数のまま計算し、彩度と明度は 0〜100 に収める |
| 色: `lch()` の負の彩度 | 色の b 成分がいつも正になる | 彩度と色相からそのまま計算する |
| 色: `(007,008,009)` | `007;008;009` と書く | `7;8;9` と書く |
| 色: とても大きな数 | 浮動小数として計算する | エラー |
| 色: ASCII でない数字と文字 | 読むことがある | エラー |
| atcolumn: `--tabhead`、`--tabspace` の Unicode の名前 | 使える | 文字そのものか `U+XXXX` |
| atcolumn: 幅が足りないときの誤りの文 | `margin too big at ...` | `no room is left in the width` |
| atcolumn: 読めないファイル | そこで終わる | そう言って残りを処理し、最後に 1 で終わる |
| atcolumn: RPN の `WIDTH` と `HEIGHT` | 高さと幅が入れ替わる | 幅と高さ |
| atcolumn: 設定ファイル | `define` などと Perl のコードも読む | `option` の行だけ |
| atcolumn: 端末がないとき | 80x24 | `COLUMNS` と `LINES` を見て、なければ 80x24 |
| ハイライト（atcolumn） | pandoc、skylighting、source-highlight | skylighting だけ。色は同じで、制御列の書き方が違う |
| ハイライト（zup） | pandoc、skylighting、source-highlight | 内蔵の irosashi と、文法のない言語は skylighting。色が一部違う |
| zup: `-T`、PDF の出力、`--textconv`、テーマ | ある | 「not supported」 |
| zup: コマンドの実行 | 引数がコマンドなら実行する | `-e` を付けたときだけ |
| zup: 画面の幅を herdr に合わせる | する | しない |
| Markdown: インデントのコードブロック | 中の `**` などを印として消す | 書かれたとおりに出す |
| Markdown: `~` 一つの取り消し線 | そのまま | 取り消し線にする（GFM） |
| Markdown: 引用の中のコードブロック（`--style=cat`） | 長い行を折り返す | 折り返さない |
| Markdown: セルの終わりの `<br>` | そのまま | 消す |

## テスト

```sh
cargo test --workspace                          # 単体テストと適合テスト
cargo test -p ansitext-color --features anstyle     # anstyle への変換も
cargo test --release -p ansitext -- --ignored  # 長い行の速さ
./bench.sh file                                 # Perl 版と、速さと出力を比べる
./compare.sh                                    # nup と zup、ansicolumn と atcolumn の出力を並べる
```

適合テストは、Perl 版の入出力の記録と 1 バイトずつ比べる。記録は [conformance](../conformance/README.md) にあり、環境変数 `ANSI_CONFORMANCE_DIR` でほかの場所を指せる。記録がなければ失敗する。Perl 版は、記録を作り直すときと、`bench.sh`、`compare.sh` にだけ要る。

## 速さ

2.7MB の日英混じりの Markdown（2026-12-22、手元の Mac、5 回の中央値）:

| | Perl 版 | Rust 版 | |
|---|---|---|---|
| `atfold -w72` | 1340 ms | 38 ms | 36 倍 |
| `atfold -sw72` | 1726 ms | 41 ms | 42 倍 |

2.7MB の日英混じりの Markdown（ANSI-Tools の `.md` を合わせたもの、2026-12-24、手元の Mac、`./bench.sh`、5 回の中央値。zup は先頭 5 行で 10 回の中央値）:

| | Perl 版 | Rust 版 | |
|---|---|---|---|
| `atfold -w72` | 891 ms | 27 ms | 33 倍 |
| `atfold -sw72` | 1218 ms | 30 ms | 41 倍 |
| `atcolumn -DBP -w160 -C2` | 2977 ms | 106 ms | 28 倍 |
| `zup --no-pager --no-highlight`（5 行） | 182 ms | 3.8 ms | 48 倍 |

## リリース

配布物は、GitHub Actions がタグから作る（`.github/workflows/release.yml`）。

1. main で次を直してコミットする。
   - `Cargo.toml` の版（`[workspace.package]` の `version`）と `Cargo.lock`
   - `CHANGELOG.md` の「Unreleased」を日付（`YYYY-MM-DD`）に
   - 依存を変えたときは `make licenses`。`licenses/runtime.txt` は、Rust の標準ライブラリと musl の表示で、手で書いたもの。リリースに使う Rust の版で、標準ライブラリの部品（ツールチェーンの `lib/rustlib/TARGET/lib/`）や musl の版が変わっていたら直す
   - `docs/zup.1.md` の `# VERSION` の版（`Cargo.toml` と違うと試験が失敗する）と、`make man`
2. push して、CI が通るのを待つ。
3. タグ `zup-vVERSION` を push する。版とタグが違うとき、`CHANGELOG.md` に日付のないときは、何も作らずに止まる。
4. 4 種類の配布物と `SHA256SUMS` の付いた、下書きのリリースができる。展開して動かしてから、手で公開する。
   - やり直すときは、先に下書きを消す（残っていると、二つ目を作らずに止まる）。
   - 途中で失敗しただけなら、GitHub で失敗した job をもう一度動かす。
   - 中身を直したときは、タグを GitHub と手元で消し、直したコミットに付け直して push する。前のタグの実行は使わない（もう一度動かしても、タグのコミットと違うので止まる）。
   - 公開した後は、タグを付け直さずに、次の版を出す。
   - 手元で作った配布物を代わりに置かない。バイナリに、作った人のディレクトリの名前が入る。
5. homebrew-tap で `bin/update-zup VERSION` を動かし、formula を直して push する。前の版の bottle の記述は消えるので、6 が済むまでは、入れるときに less をコンパイルする。
6. bottle（less もビルド済みのパッケージ）を作る。
   - `gh workflow run bottle.yml -R tecolicom/homebrew-tap -f formula=zup-pager` で、4 つの環境の bottle の付いた、下書きのリリース `zup-pager-VERSION` ができる。手で公開する。
   - 公開した後、homebrew-tap で `bin/update-bottle zup-pager` を動かし、formula を push する。

手元では `make dist-test TARGET=aarch64-apple-darwin` で、同じ配布物を作って確かめられる。`./release-test.sh` は、下書きを作るスクリプトの試験で、GitHub には触らない。
