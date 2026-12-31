# zup

**zup** shows files in the terminal in as many columns as it has room for, page by page, and Markdown formatted, with its tables and images. It lays the text out and gives it to `less`, so you search and move as you always do.

![The README of zup in two columns](docs/images/markdown.png)

## Features

- **Columns and pages.** A wide terminal is used to its right end. The number of columns follows its width.
- **Markdown.** Headings and code in color, paragraphs joined and folded, tables drawn to fit the column, and images in iTerm2, Ghostty, kitty and herdr, also in tmux.
- **Files side by side.** `-V` puts each file in a column, and `-L` each file in a row which is scrolled sideways.
- **Any language.** Wide characters and ANSI colors are measured as they are seen, and Japanese text is broken by its rules.
- **Shown as it comes.** The output of a slow command is shown a page at a time, before it ends.
- **Your options.** The defaults and options of your own are written in `~/.config/zup/zuprc`.

Two files, one above the other, each in a row of pages (`zup -L -C2,2`):

![Two source files in rows of pages](docs/images/lateral.png)

## Install

There is no release yet. From the source, with Rust 1.93 or later:

```sh
git clone https://github.com/tecolicom/zup-pager
cd zup-pager
cargo install --locked --path bins/zup-pager
```

With the first release, Homebrew will have it for macOS and Linux:

```sh
brew install tecolicom/tap/zup-pager
```

## Usage

```sh
zup README.md                 # Markdown, in columns
zup -L src/main.rs            # a row of pages, scrolled sideways
zup -V en.txt ja.txt          # files side by side
zup -C2,2 file.txt            # two columns and two rows
zup -e make test              # the output of a command
zup -s cat README.md          # Markdown to the standard output
git diff --color=always | zup # the standard input
```

As the pager of `man`:

```sh
export MANPAGER=zup MANWIDTH=80
```

`MANWIDTH` makes the lines of the page fit in a column; without it, `man` may make them as wide as the terminal.

`zup --help` shows the options, and the [manual](docs/zup.1.md) tells all of them, with the keys and the settings.

## less and skylighting

zup runs `less`, and gives it keys to move by the page. They need `less` 661 or later, and images need 715 or later. With an older one, zup shows the text without them. A [build of less](https://github.com/kaz-utashiro/less) for text in pages keeps the pages in place when you search.

Source files and the code in Markdown are colored by [skylighting](https://github.com/jgm/skylighting), when it is installed. Nothing else changes without it.

## Coming from nup and mdee

zup does in one command what [nup](https://github.com/tecolicom/App-nup) and [mdee](https://github.com/tecolicom/App-mdee), written in Perl, do together, and starts much faster. A command is run only with `-e`: `nup man ls` is `zup -e man ls`. Output to PDF, the themes of mdee, SVG and Mermaid are not supported. The manual has [all the differences](docs/zup.1.md#differences-from-nup-and-mdee).

## Crates in this repository

zup is made of libraries which can be used without it. They are not on crates.io yet.

| Crate | What it does |
|-------|--------------|
| `ansitext` | Folds, cuts and measures text with ANSI sequences and wide characters |
| `ansitext-color` | Makes ANSI sequences of short names of colors |
| `ansitext-column` | Lays text out in columns and pages, with borders |
| `ansitext-markdown` | Formats Markdown for the terminal |
| `ansitext-highlight` | Colors source code by `skylighting` |
| `ansitext-image` | Shows images in the terminal, also in tmux |
| `getopt-ex` | Reads options, and definitions of options in a file |

`bins/ansitext-tools` has the commands `atfold` and `atcolumn`, which fold a text and lay it out in columns.

The [document for the developers](docs/development.ja.md) is in Japanese.

## License

Copyright © 2026 Office TECOLI, LLC and Kazumasa Utashiro.

zup is under the [MIT License](LICENSE). The licenses of the libraries in its binary are in [THIRD-PARTY-LICENSES](THIRD-PARTY-LICENSES).
