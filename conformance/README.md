# conformance

Perl 版（`Text::ANSI::Fold` など）の入力と出力の記録。ほかの言語の実装は、この記録をバイト単位で再現する。

| ファイル | 内容 |
|---|---|
| `data/lib.jsonl` | ライブラリの呼び出し。モジュールの `.t` が行う呼び出しと、固定した乱数の種で作った件。`id` が `hard` の件は、色付きや行幅以上の `prefix`、壊れた制御列などを含む。`id` が `word` の件は、語の中の記号、改行しない空白、いろいろな文字体系の語を含む |
| `data/cli.jsonl` | `ansifold` コマンドの実行結果 |
| `data/color.jsonl` | `Term::ANSIColor::Concise` の呼び出し。モジュールの `.t` が行う呼び出しと、固定した乱数の種で作った件 |
| `data/border.jsonl` | `App::ansicolumn::Border` の枠のスタイル |
| `data/column.jsonl` | `ansicolumn` コマンドの実行結果。入力は `data/column-input/` |
| `data/column-known.txt` | Rust 版の `atcolumn` と一致しなくてよい `column.jsonl` の件 |
| `data/nup-default.out` | PATH にある `nup` コマンドの出力（`--no-pager --no-highlight en.txt`、170x24、制御端末なし）。`gen-column.pl` が作る |
| `divergence.md` | 承認された違いの一覧 |

1 行目は使った Perl、Unicode、モジュールの版。2 行目から 1 件 1 行の JSON で、文字は ASCII だけを使う。

| `op` | 入力 | `out` |
|---|---|---|
| `fold` | `in` `opt` | `[折った部分, 残り, 幅]` |
| `chops` | `in` `opt` `widths`（幅の並びのとき） | `[[行, …], [幅, …]]` |
| `width` | `in` `opt` | 数 |
| `substr` | `in` `opt` `offset` `length` `replacement` | 文字列か `null` |
| `unfold` | `in` `opt`（`newline` `interscript`） | 文字列 |
| `cli` | `args` `in` | `status` と、成功したときの `stdout` |

`opt` は Perl の設定名で、デフォルトと違うものだけを持つ。幅の並びでの負の数は「残り全部」を表す。Perl 版が例外で終わる件は、`out` の代わりに `"err":true` を持つ。

記録に含めないもの: 関数で渡す `prefix`、`tornwide => 'left'`（`right` と `split` は `splitwide` として記録する）、行の配列を渡す `ansi_unfold`、1 行が 4000 文字を超える件、Perl 版の不具合で例外になる件（結合文字の付いた文字の重ね打ちと、行が埋まった直後の `ESC[?1m` など）。

## color.jsonl

1 行目は使った Perl とモジュールの版。2 行目からの各件は `op` `spec` `opt` `class` と、`out` か `"err":true` を持つ。

| `op` | 入力 | `out` |
|---|---|---|
| `code` | `spec` | `ansi_code` の文字列 |
| `pair` | `spec` | `{"start":…, "end":…, "el":0 か 1}` |
| `apply` | `spec` `text` | `ansi_color` の文字列 |
| `object` | `spec` | `color_object` の `[r, g, b]` |

`opt` は Concise のパッケージ変数 `rgb24` `linear_256` `linear_gray` `no_reset_el` `split_ansi` `no_cumulative` `no_color` の値（0 か 1）を全部持つ。`apply` は、`ansi_color` の持つ色の控えを使わずに、その設定で 1 組ずつ色を付け直した結果。

`class` が `exact` の件はバイト単位で再現する。`approx` の件は色空間の計算か修飾子を通る（`hsl(` `lch(` `lab(`、色の後の修飾子、1 成分 3 桁以上の hex、`object` の全件）ので、色の値の近さで比べる。

色名の表は `bin/gen-colornames.pl` が `Graphics::ColorNames->new` の知っている名前（X の scheme）から作る。

## border.jsonl

1 行目は使った Perl と App::ansicolumn の版。2 行目からの各件は、`style`（`--bs` の値）、`inset`（`[左, 右]` か `null`）と、次のどちらかを持つ。

- `get`: `top` と `bottom` は `get(place)` の文字列。`left` `center` `right` は `get(place, row)` を row 0（上の線の行）、1（中）、2（下の線の行）で呼んだ 3 つの文字列
- `geometry`: `geometry` の値。不正なスタイルは代わりに `"err":true`

対象は `styles` の返す全部のスタイル（`App::ansicolumn::default` の star と square を含む）と、部品の指定（`STYLE:DRAW:BLANK`）、`+` の合成、`-` の名前、`inset` の組。

## column.jsonl

1 行目は使った Perl と App::ansicolumn の版。2 行目からの各件は `args`（引数）、`files`（`data/column-input/` からの相対の名前）、`stdin`（標準入力に与えたファイル、あれば）、`env`（足した環境変数）、`status`、`out`（標準出力）と、`status` が 0 でないときの `stderr` を持つ。

`ansicolumn` は、`GETOPTEX_NO_USER_SETTINGS=1` で設定ファイルを読まず、`COLORTERM` `NO_COLOR` `ANSICOLOR_*` `COLUMNS` `LINES` を除き、制御端末なし（`setsid`）で走らせる。端末の大きさは、`/dev/tty` が開けないので 80x24 になる（`COLUMNS` と `LINES` は見ない）。

`column-known.txt` は 1 行に 1 件で、`id`、タブ、`docs/development.ja.md` の「Perl 版との違い」の項目を書く。

`nup-default.out` は zup のテスト（`default_layout`）が比べる。nup の中で走る ansicolumn も制御端末なしで 80x24 をとるので、高さは 24 行から決まる。

## 作り直す

Perl 版のリポジトリを並べて置いた場所（ANSI-Tools）を引数で受け取る。スクリプトは必要な版と違えば止まる。いまの記録は、Text::ANSI::Fold 2.47 のあとの未リリースのコミット `5bf1cc0`（追い込みのあとのリンクの終わり）と、App::ansicolumn 2.04 で作った。

```sh
perl bin/gen-lib.pl ../../ANSI-Tools > data/lib.jsonl
perl bin/gen-cli.pl ../../ANSI-Tools > data/cli.jsonl
perl bin/gen-color.pl ../../ANSI-Tools > data/color.jsonl
perl bin/gen-border.pl ../../ANSI-Tools > data/border.jsonl
perl bin/gen-column.pl ../../ANSI-Tools > data/column.jsonl
perl bin/gen-colornames.pl | rustfmt --edition 2024 > ../crates/ansitext-color/src/names.rs
```

文字の幅の表（`crates/ansitext/src/tables.rs`）は `bin/gen-tables.pl`、枠の表（`crates/ansitext-column/src/styles.rs`）は `bin/gen-styles.pl` が作る。

基準の版を上げるときは、スクリプトの `%want` を直して作り直し、`git diff` で違いを見てから追いかけるかを決める。
