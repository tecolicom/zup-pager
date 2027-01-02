# Changelog

## 0.2.0 - Unreleased

- Source files and the code in Markdown are colored without `skylighting`, by grammars inside zup. `skylighting` is used for the other languages when it is installed, and for all of them with `--highlight=sky`. Some colors are different.
- The styles of `--highlight=:STYLE` are `ajisai`, `hydrangea` and the files of the color themes of VS Code. Those of `skylighting` need its name: `--highlight=sky:STYLE`.
- Rust 1.94 or later is needed to build it.
- `--folio` shows the text on pages of a color, light in a dark terminal, as the leaves of a book. `--white-board` and the other three are now names of it, and have no border.
- The color of a code block no longer runs over the screen at the last page of `-L`, which happened when a line ended with a punctuation mark brought back from the next one.
- In a single column, more than one file is not divided into pages either: each is in a border as long as the file. The number of the page, always 1/1, is not shown there. `-P` divides a single column into pages.
- With `-L`, Return goes to the first page of the next file.

## 0.1.0 - 2026-12-31

The first release.

- Files in columns and pages, through `less`, with keys to move by the page.
- Markdown: headings, code, lists, quotes, tables, links and images, at three levels which can be changed in `less`.
- Files in rows (`-L`) and in columns (`-V`).
- Source files colored by `skylighting`.
- The standard input and the output of a command (`-e`) shown as they come.
- Images in iTerm2, Ghostty, kitty and herdr, also in tmux.
- Options of your own in `~/.config/zup/zuprc`.
