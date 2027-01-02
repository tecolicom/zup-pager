# zup

**zup** displays files in the terminal in columns and pages. It also renders Markdown, including tables and images. The result goes to `less`, so you search and move as you always do.

![The README of zup in two columns](docs/images/markdown.png)

The versions 0.x are trial releases: the options and the behavior may change from one to the next. The [changelog](CHANGELOG.md) tells the changes.

## Features

- **Columns and pages.** zup makes full use of a wide terminal: the number of columns follows its width.
- **Markdown.** Headings and code in color, paragraphs joined and folded, tables drawn to fit the column, and images in iTerm2, Ghostty, kitty and herdr, also in tmux.
- **Source code in color.** Syntax highlighting of the main languages, in files and in the code of Markdown.
- **Files side by side.** `-V` puts each file in a column, and `-L` each file in a row which is scrolled sideways.
- **Any language.** Wide characters and ANSI colors are measured as they are seen, and Japanese text is broken by its rules.
- **Shown as it comes.** The output of a slow command is shown a page at a time, before it ends.
- **Your own options.** Set defaults and define new options in `~/.config/zup/zuprc`.

Two files, one above the other, each in a row of pages (`zup -L -C2,2`):

![Two source files in rows of pages](docs/images/lateral.png)

Light pages in a dark terminal, as the leaves of a book (`zup --folio`):

![The README of zup on light pages in a dark terminal](docs/images/folio.png)

## Install

With Homebrew, on macOS and Linux:

```sh
brew install tecolicom/tap/zup-pager
```

It comes with a `less` of its own, which zup alone uses. Otherwise you also need `less`, which most systems have.

The [releases](https://github.com/tecolicom/zup-pager/releases) have binaries for macOS and Linux, on ARM and Intel: put `zup` in a directory of your `PATH`.

From the source, with Rust 1.94 or later:

```sh
git clone https://github.com/tecolicom/zup-pager
cd zup-pager
cargo install --locked --path bins/zup-pager
```

## Usage

```sh
zup README.md                 # Markdown, in columns
zup -L src/main.rs            # a row of pages, scrolled sideways
zup -V en.txt ja.txt          # files side by side
zup -C2,2 file.txt            # two columns and two rows
zup --folio README.md         # on light pages in a dark terminal
zup -e make test              # the output of a command
zup -s cat README.md          # Markdown to the standard output
zup --no-pager README.md      # without less
git diff --color=always | zup # the standard input
```

Type `q` to quit, as in `less`.

When there is room for a single column only, as in a terminal of 80 columns, one file is shown as plain `less` shows it, without pages and borders, also with `-L`. More files are shown each in a border, as long as the file. Give `--no-auto-paginate` to have the pages there too.

As the pager of `man`:

```sh
export MANPAGER=zup MANWIDTH=80
```

`MANWIDTH` makes the lines of the page fit in a column; without it, `man` may make them as wide as the terminal.

`--folio` without a color makes the pages the opposite of the terminal, which is known by `TERM_BGCOLOR`, as `#000000`, and light when that is not set. `--folio=light`, `--folio=dark` or a color as `--folio=ivory` chooses them. To have them always, write `option default --folio` in `~/.config/zup/zuprc`.

`zup --help` lists the options. The [manual](https://github.com/tecolicom/zup-pager/blob/main/docs/zup.1.md), also shown by `man zup` when it is installed by Homebrew, describes each of them, the keys and the settings.

## less

zup runs `less`, and gives it keys to move by the page. They need `less` 661 or later, and images need 715 or later. With an older one, zup shows the text without them. A [build of less](https://github.com/kaz-utashiro/less) for text in pages keeps the pages in place when you search; the zup of Homebrew has it inside.

If you see codes like `ESC[1m` instead of colors, your `LESS` variable has no `-R`: zup sets `LESS=-R` only when you have not set `LESS` yourself.

## Syntax highlighting

zup highlights some 90 languages by itself, by [irosashi](https://github.com/frostybee/irosashi) and grammars of TextMate. If [skylighting](https://github.com/jgm/skylighting) is installed, it colors the languages which zup does not know.

## Coming from nup and mdee

zup does in one command what [nup](https://github.com/tecolicom/App-nup) and [mdee](https://github.com/tecolicom/App-mdee), written in Perl, do together, and starts much faster. A command is run only with `-e`: `nup man ls` is `zup -e man ls`. The settings of nup and mdee are not read: write yours in `~/.config/zup/zuprc`. Output to PDF, the themes of mdee, SVG and Mermaid are not supported. The manual has [all the differences](https://github.com/tecolicom/zup-pager/blob/main/docs/zup.1.md#differences-from-nup-and-mdee).

## Crates in this repository

zup is made of libraries which can be used without it. They are not on crates.io yet.

| Crate | What it does |
|-------|--------------|
| `ansitext` | Folds, cuts and measures text with ANSI sequences and wide characters |
| `ansitext-color` | Converts short color names to ANSI sequences |
| `ansitext-column` | Lays text out in columns and pages, with borders |
| `ansitext-markdown` | Formats Markdown for the terminal |
| `ansitext-highlight` | Colors source code, with grammars of its own or by `skylighting` |
| `ansitext-image` | Shows images in the terminal, also in tmux |
| `getopt-ex` | Reads options, and definitions of options in a file |

`bins/ansitext-tools` has the commands `atfold` and `atcolumn`, which fold a text and lay it out in columns.

The [document for the developers](https://github.com/tecolicom/zup-pager/blob/main/docs/development.ja.md) is in Japanese.

## License

Copyright © 2026-2027 Office TECOLI, LLC and Kazumasa Utashiro.

zup is under the [MIT License](LICENSE). The licenses of the libraries in its binary are in [THIRD-PARTY-LICENSES](THIRD-PARTY-LICENSES).
