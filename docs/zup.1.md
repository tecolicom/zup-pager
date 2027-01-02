---
title: ZUP
section: 1
header: zup manual
---

# NAME

zup - display files in columns and pages, and render Markdown

# VERSION

Version 0.1.0

The versions 0.*x* are trial releases. The options and the behavior may change from one to the next.

# SYNOPSIS

**zup** [*options*] *file* ...

**zup** [*options*] **-e** *command* [*argument* ...]

*command* | **zup** [*options*]

The most common options are these. See [OPTIONS] for all of them.

     -C  --pane=#[,#]       number of columns, and rows (e.g., 2,2)
     -L  --lateral          each file in a row, the next one below
     -V  --[no-]parallel    each file in a column, the next one on
                            the right
     -s  --style=#          nup (default), pager, cat, filter or raw
     -h  --help             show help

# DESCRIPTION

**zup** lays out text in as many columns as the terminal has room for, divides it into pages as high as the screen, and shows them with `less`(1).

A file whose name ends with `.md`, `.markdown`, `.mkd` or `.mdown` is formatted as Markdown: the headings and the code are colored, the paragraphs are joined and folded, the tables are drawn with rules, and the images are shown in the terminals which can. Other files are shown as they are, and source files are colored by their syntax when the `skylighting` command is installed.

The arguments are always files. Without a file, or for the name `-`, the standard input is read; without a file on a terminal, the usage is shown. A command is run only with **-e**.

Text with ANSI color sequences and wide characters is laid out by the width which is seen, and Japanese text is broken by its rules.

The options may be given after the names of the files too. `--` ends the options.

# OPTIONS

## General Options

     -h  --help             show help
         --version          show version
     -e  --exec             run the command, and show its output: the
                            options end at the command
     -n  --dryrun           print the options of the layout, and
                            the pager
     -d  --debug            show what is decided
         --geometry         print the size of the terminal and panes

**-h**, **--help**
:   Show the usage.

**--version**
:   Show the version.

**-e**, **--exec**
:   Run a command and show its output. The options end here: what follows is the command and its arguments. The lines of the standard error are shown in color, among the others (see **--colormap**).

**-n**, **--dryrun**
:   Print the layout, as a command line of `atcolumn`, and the pager, and show nothing. `atcolumn` takes the options of `ansicolumn`(1), and does not come with **zup**. With a **--style** other than `nup` there is no layout to print, and with **--geometry** nothing is printed.

**-d**, **--debug**
:   Show what is decided, on the standard error: the arguments after the settings are read, the size of the terminal, the columns, the pager and its keys.

**--geometry**
:   Print the size of the terminal, the columns and the border as `key=value` in one line, and exit. No file is read and no command is run. This is for a program which formats a text before it gives it to **zup**.

    `device` is always `tty`. `width` and `lines` are the size of the terminal, and `panes` is the number of columns. `top`, `bottom`, `left`, `right` and `center` are the lines and columns which the border takes, `center` being those between two panes. `inset` is the margin on the left and the right of the text, and `span` is the width of the text in a pane. `height` is the height of a page, and is told only when there are pages.

    One file in a single column has no border (see **--auto-paginate**), and that is the width which is told for one name; the file is not opened. Without a name, the number of files is not known, and the width in the border is told, as with **--no-auto-paginate**.

## Layout Options

     -C  --pane=#[,#]       number of columns, and rows (e.g., 2,2)
     -1 .. -9               same as -C1 .. -C9
     -R  --row=#            number of rows
     -G  --grid=#x#         number of columns and rows (e.g., 2x2)
     -S  --pane-width=#     pane width (default: 85)
     -w  --width=#          output width
     -P  --page=#           page height in lines
     -L  --lateral          each file in a row, the next one below
     -V  --[no-]parallel    each file in a column, the next one on
                            the right
         --paginate         divide the columns of -V into pages
     -F  --no-paginate      disable page mode
     -A  --auto-paginate    no pages in a single column (default: on)
     -H  --filename         file name on border (default: on), or
                            path by --filename=path
         --[no-]page-number page number on border (default: on)
     -D  --document         document mode (default: on)
    --ac --column-opts      options for ansicolumn, up to --

**-C** *C*[,*R*], **--pane**=*C*[,*R*]
:   The number of columns, and of rows when it is given after a comma. Without it, there are as many columns of the width of **--pane-width** as fit.

**-1** .. **-9**
:   The same as **-C1** .. **-C9**.

**-R** *R*, **--row**=*R*
:   The number of rows.

**-G** *C*x*R*, **--grid**=*C*x*R*
:   The same as **-C** *C*,*R*.

**-S** *N*, **--pane-width**=*N*
:   The least width of a column, by which the number of columns is decided. The default is 85.

**-w** *N*, **--width**=*N*
:   The width of the output, in place of that of the terminal.

**-P** *N*, **--page**=*N*
:   The height of a page in lines. A single column is divided into pages too when it is given. It has no effect with **-V** but not **--paginate**.

**-L**, **--lateral**
:   Show each file in a row of its own, and the next one below. See [LAYOUT]. **--no-lateral** turns it off.

    It is ignored with **--output** and with **--no-paginate**. One file in a single column has no pages (see **--auto-paginate**), unless **-P** is given, and is not scrolled sideways either: with the default **--pane-width** of 85, this is so in a terminal narrower than 170 columns. To have a row of pages there, add **--no-auto-paginate**.

    A program which gives several files in one text gives **--ac --pages --** with it. With **-V** in place of **-L**, such a text is scrolled sideways too, unless **--no-lateral** is given.

**-V**, **--[no-]parallel**
:   Show each file in a column of its own, and the next one on the right. See [LAYOUT].

**--paginate**
:   Divide the columns of **-V** into pages.

**-F**, **--no-paginate**
:   Do not divide the text into pages: the whole of it is split evenly into the columns.

**-A**, **--auto-paginate**
:   Do not divide the text into pages when there is room for a single column only, and draw no border then, unless **--border-style** is given. This is the default, and **--no-auto-paginate** turns it off. With more than one file, a border is drawn around each file, as long as the file, with its name on the top.

    The pages are kept when the number of rows or the height of a page (**-P**) is given, and for more than one file with **-L**. It does nothing for more than one file with **-V**.

**-H**, **--filename**, **--filename=path**
:   Show the name of each file on the border when there is more than one. This is the default, and **--no-filename** turns it off. Only the last part of the path is shown; **--filename=path** shows all of it.

**--[no-]page-number**
:   Show the number of the page on the border. This is the default.

**-D**, **--document**
:   Lay out the text as a document: lines are folded at words, and by the rules of Japanese text. This is the default, and **--no-document** turns it off.

**--ac** *options* ... **--**, **--column-opts** *options* ... **--**
:   Give options of `ansicolumn`(1) which **zup** does not have, up to `--`:

        zup --ac --tabstop 4 -- file.c

    A single option can be given without `--`, as `--ac=--tabstop=4`.

## Style Options

    --bs --border-style=#   border style (default: heavy-box)
    --cm --colormap=#       color mapping (LABEL=COLOR): TEXT and
                            BORDER of the panes, h1 and the others
                            of Markdown, STDERR of -e (default: R)
         --folio[=#]        text on folios: light, dark, or a color
                            (default: the opposite of the terminal)
         --no-folio         no folios
         --white-board      same as --folio=white
         --black-board      same as --folio=black
         --green-board      same as --folio=green
         --slate-board      same as --folio=slate
    --hi --highlight[=#]    syntax highlight of files (default: on)
         --no-highlight     disable syntax highlight (--no-hi)
    --ls --line-style=#     none, truncate, wrap or wordwrap
         --boundary=#       fold boundary: word, space or none
         --runin=#          run-in width for line breaking
         --runout=#         run-out width for line breaking
         --runlen=#         set both run-in and run-out

**--bs**=*style*, **--border-style**=*style*
:   The style of the border. The default is `heavy-box`, and `none` for one file in a single column without pages. `box`, `round-box`, `frame`, `line`, `hline`, `shadow`, `space` and others are there. The parts to draw may be given after a colon, as `frame:bc` for the bottom line and the lines between the columns. A number at the end, as `box:1` or `frame:bc1`, gives each column lines of its own, with as many spaces between the columns.

**--cm**=*label*=*color*, **--colormap**=*label*=*color*
:   Set a color. The labels in upper case are those of the columns: `TEXT`, `BORDER`, and `STDERR` for the standard error of the command of **-e** (default `R`, red). Those in lower case are the parts of Markdown: `h1` to `h6`, `bold`, `italic`, `strike`, `link`, `image`, `image_link`, `image_missing`, `code_inline`, `code_block`, `code_mark`, `code_tick`, `code_info`, `emphasis_mark`, `bold_mark`, `italic_mark`, `strike_mark`, `link_mark`, `br_mark`, `definition_mark`, `blockquote`, `horizontal_rule`, `comment`, `meta_mark` and `meta_block`.

    The colors are written as in Term::ANSIColor::Concise: `R` is red, `DB` is bold blue, `W/R` is white on red, and `<orange>` is a name.

**--folio**[=*color*], **--no-folio**
:   Show the text on folios, the leaves of a book, side by side, with their margins and without a border. The folios are `light` or `dark`. When the color is left out, they are the opposite of the terminal, by **--mode** or `TERM_BGCOLOR`: light in a dark terminal, which is good for reading a document, and dark in a light one. They are light when the background is not known. A color may be given in place of them: `white`, `black`, `green`, `slate`, another name as `ivory`, or a color as `#fffff0`. The colors of the text, Markdown and the code are chosen for the folio, and not for the background of the terminal. **--border-style** and **--colormap** are used in place of those of the folio.

**--white-board**, **--black-board**, **--green-board**, **--slate-board**
:   The same as **--folio** of the color.

**--hi**[=*name*], **--highlight**[=*name*], **--no-highlight**
:   Color the source files and the code in Markdown by their syntax. This is the default. The language is told from the name of the file, or from the first line of a script. The standard input, the output of **-e**, a source file larger than 256 KB, and the source files in a **--style** other than `nup` are not colored.

    **zup** knows the main languages itself. One which it does not know, as `m4`, is colored by the `skylighting` command when it is there. With a *name*, one of the two does it all: `irosashi` or `iro` is the one inside **zup**, and `skylighting`, `sky` or `pandoc` is the command.

    A style may be given after a colon, as `--highlight=:hydrangea` or `--highlight=sky:kate`. Without it, the style is `ajisai` on a light background and `hydrangea` on a dark one. The other styles are a file of a color theme of VS Code, in JSON, whose name has `/` or `.` in it; and for `skylighting`, the name of a style of it, or a file of its theme.

**--ls**=*style*, **--line-style**=*style*
:   What is done to a line longer than a column: `none`, `truncate`, `wrap` or `wordwrap`.

**--boundary**=*where*
:   Where a line may be broken: `word` not in a word, `space` only at spaces, and `none` anywhere.

**--runin**=*N*, **--runout**=*N*, **--runlen**=*N*
:   How many columns a character which may not start or end a line can be moved by, to the line before it (**--runin**) or to the next one (**--runout**). **--runlen** sets both.

## Pager Options

         --pager=#          pager command (empty to disable)
         --no-pager         disable pager
     -o  --output=FILE      output file
         --[no-]partial     show a page not full when the input stops
                            for a second (default: on)

**--pager**=*command*
:   The pager. An empty one is the same as **--no-pager**. Without this option, it is that of `ZUP_PAGER`, or `less --file-size`, which reads all the text before it shows it, so that the percentage is known. `less` stays until `q` is typed, also when the text is short; to end then, give it `-F`:

        zup --pager='less -F' file

**--no-pager**
:   Write to the standard output.

**-o** *file*, **--output**=*file*
:   Write to a file, without the pager. PDF is not supported.

**--[no-]partial**
:   When the input stops for a second, show the page which is not full yet. This is the default. See [STREAMING].

## Markdown Options

         --[no-]markdown    Markdown or not, whatever the names are
         --level=#          0: the source, 1: colored, 2: formatted
                            (default); ESC 0, ESC 1 and ESC 2 change
                            it in less
     -s  --style=#          nup (default), pager, cat, filter or raw
     -f  --filter           same as --style=filter
     -p  --plain            same as --style=pager
     -m  --mode=#           light or dark (default: by TERM_BGCOLOR)
     -B  --base-color=#     base color of the headings
         --show=LABEL[=#]   color the label or not (e.g., bold=0)
    --hm --heading-markup[=#] inline markup in headings (=0 off)
         --[no-]fold        fold the lines (default: on)
         --fold-width=#     fold width (default: pane width - run-in)
         --[no-]refill[=#]  join the lines of a paragraph:
                            commonmark, breaks, qiita, zenn or none
                            (default: commonmark when folding is on)
     -r                     reverse the default of --refill
         --[no-]table       format the tables (default: on)
    --ts --table-style=#    lattice (default), 3line or simple
         --[no-]rule        rules of box drawing in tables
                            (default: on)
         --[no-]trim        trim the spaces of the cells (default: on)
         --keep TYPE=WHAT   kept in one pane: heading-with=N,
                            item-with=N, table=none|row|head|all
         --image[=#]        show the images: png, jpeg and gif
                            (default: all)
         --no-image         do not show the images
         --image-inline=#   give an image by its file or data

**--[no-]markdown**
:   Take the text as Markdown, or not, whatever the names of the files are. The standard input is Markdown only with this option, and so is the output of **-e**, unless the name of the command itself ends as that of a Markdown file.

**--level**=*N*
:   How much is formatted. 0 is the source as it is, 1 is the source in color, and 2 is all formatted (default). See [MARKDOWN].

**-s** *style*, **--style**=*style*
:   What is done with the text: `nup` (default), `pager`, `cat`, `filter` or `raw`. See [MARKDOWN].

**-f**, **--filter**
:   The same as **--style=filter**.

**-p**, **--plain**
:   The same as **--style=pager**.

**-m** *mode*, **--mode**=*mode*
:   `light` or `dark`: the colors for the background of the terminal. Without it, `TERM_BGCOLOR` tells, and the default is `light`.

**-B** *color*, **--base-color**=*color*
:   The color from which those of the headings are made.

**--show**=*label*[=*N*]
:   Color a part or not: `--show=bold=0` leaves the bold text as it is written. The labels are `all`, `header`, `h1` to `h6`, `bold`, `italic`, `strike`, `code_inline`, `blockquote`, `horizontal_rule` and `definition_mark`.

**--hm**[=**0**], **--heading-markup**[=**0**]
:   Format the marks in the headings too, as those of bold. `=0` turns it off.

**--[no-]fold**
:   Fold the lines, with the indent of the lists and the marks of the quotes kept. This is the default, but for the styles `filter` and `raw`.

**--fold-width**=*N*
:   The width to fold the lines at. The default is the width of a column less that of **--runin**, which is 4 for Markdown; with the styles `pager` and `cat`, it is the width of the terminal.

**--[no-]refill**[=*mode*]
:   Join the lines of a paragraph. *mode* tells which line breaks are kept:

    `commonmark`
    :   Only the hard ones, which are two spaces, a backslash or `<br>` at the end of a line. This is the default when the lines are folded.

    `breaks`, `qiita`, `zenn`
    :   All of them.

    `none`
    :   The lines are left as they are, the same as **--no-refill**. This is the default when the lines are not folded.

**-r**
:   Reverse the default of **--refill**.

**--[no-]table**
:   Format the tables. This is the default. A table wider than the column is made to fit by wrapping its cells.

**--ts**=*style*, **--table-style**=*style*
:   `lattice` (default) has lines between the columns, `3line` has a rule above, below and under the header, and `simple` has rules under the header and the table.

**--[no-]rule**
:   Draw the lines of the tables with box-drawing characters. This is the default.

**--[no-]trim**
:   Take away the spaces around the text of a cell. This is the default.

**--keep** *type*=*what*[,...]
:   What is kept in one column, and not divided between two. It may be repeated, or the settings joined by commas, as `--keep table=all,heading-with=3`.

    `table`
    :   `none`; `row`, the lines of a row; `head` (default), a row, and the header with the first row; or `all`, the whole table.

    `heading-with`
    :   The number of lines kept with the heading above them (default 1).

    `item-with`
    :   The number of lines of the description kept with a list item or a term (default 1).

**--image**[=*types*], **--no-image**
:   Show an image below the line of Markdown which refers to it. *types* are separated by commas, as `--image=png,gif`. This is the default, but it needs a terminal and a `less` which can; see [IMAGES].

**--image-inline**=*how*
:   How the image reaches the terminal: with `file`, the terminal reads it by its path, and with `data`, its contents are put in the text, as is needed over ssh. The terminal is asked which it can when this is not given, so it is seldom needed. In tmux it is not used.

# LAYOUT

There are three ways to lay out the files. The number of files makes no difference: one file, the standard input and the output of a command are laid out as each of the files is.

## Pages

A file is divided into pages, which fill the width of the screen and go on below. The next file starts on a new row.

    zup a b c

        a1 a2
        a3
        b1 b2
        c1 c2
        c3

With rows, as **-C2,2**, the screen is divided into as many rows of pages.

## A row for each file: -L

All the pages of a file are in one row, as high as the screen. Scroll sideways to read on. The next file is below.

    zup -L a b c

        a1 a2 a3 ->
        b1 b2
        c1 c2 c3 ->

With rows, as **-L -C3,2**, the screen shows as many files, one above another, and they are scrolled sideways together. A text and its translation can be read so.

## A column for each file: -V

A file is one column, as long as the file. Scroll down to read on. The next file is always on the right. As many columns as fit are on the screen, but no more than the files, unless **-C** is given.

    zup -V a b c

        a  b  c  ->
        |  |  |
        v  v  v

With **--paginate**, the columns are divided into pages, and the number on the border is that of the page in its file:

    zup -V --paginate a b c

        a1 b1 c1 ->
        a2 b2 c2
        a3    c3

With **--output**, which is not scrolled, the files which do not fit are below.

## The names and the numbers

The name of the file is at the left of the top border, when there is more than one, and the number of the page is at the right. The triangles tell where there is more: those of the name above and below, and those of the number on the left and the right. A filled one tells that there is a page or a file in that direction, and an open one that there is none.

    ▴ file ▿              ◂ 2/12 ▸

With **-V** and no pages, the number is that of the file. With a border which has no top line, the number is in the middle of the bottom line.

A program which gives several files to **zup** in one text can tell the name of each by this sequence, at the start of the text or of a part of **--ac --pages --**:

    \033]2674;file=NAME\033\\

The name is in UTF-8, and `%`*XX* is a byte of it.

# KEYS

**zup** gives these keys to `less` 661 or later. The up and down arrow keys do the same as `k` and `j`, and with **-L** and **-V** the left and right ones the same as `h` and `l`.

| Key | Pages | -L | -V | -V --paginate |
|---|---|---|---|---|
| `j` `d` `^D` | next page | next file | as usual | next page |
| Return | next page | top of next file | as usual | next page |
| `k` `u` `^U` | prev page | prev file | as usual | prev page |
| `h` `,` | as usual | prev page | prev file | prev file |
| `l` `.` | as usual | next page | next file | next file |
| Space `f` | as usual | screen right | as usual | as usual |
| `b` | as usual | screen left | as usual | as usual |
| `H` `<` | as usual | left end | left end | left end |
| `L` `>` | as usual | right end | right end | right end |
| `g` | as usual | left end | as usual | as usual |
| `G` | as usual | right end | as usual | as usual |
| `J` | last page | last file | as usual | last page |
| `K` | first page | first file | as usual | first page |

*page* is a screen, or the height of a pane when there are rows. With **-L**, Space and `b` move by all the pages on the screen, and Return goes to the first page of the next file, while `j` stays at the same place across the row. In a single column without pages, all the keys are those of `less`, but for those of Markdown below.

For Markdown, ESC 0, ESC 1 and ESC 2 show the text again at that level (see **--level**), at the same place. The pager has to be `less`. They are not there with **-L**, nor with **-V** for more than one file, nor with **--style=pager**, nor when `LESSSECURE` is set.

The keys are put in `LESSKEY_CONTENT`, after those already in it. `ZUP_LESSKEY` has the keys for **-L** and **-V** in place of those of **zup**. When it is set, also empty, no keys are added for the pages without them. It does not change the keys of the levels of Markdown.

`less` 710 or later stops at the right end of a row.

When the rows leave some lines of the screen, `LESS_LINES` is set to leave them out, unless it is set already.

## Searching

The **zup** of Homebrew has a `less` of its own inside, <https://github.com/kaz-utashiro/less>, which searches and moves by the page. `man less` does not describe it, as it shows the manual of another `less`. It differs in this:

- A search shows whole pages, from the top of the screen.
- `/` stays where it is when there is a match on the screen, and goes to the next screen with one when there is not.
- `n` goes to the next screen with a match, and `N` to the previous one. They do not stop at each match of a screen, as all of them are in sight.
- With **-L** they go along the row, in the order of the pages.
- With **-L** the row is moved by whole pages, and a number before `h` or `l` is a count of pages: `2l` goes two pages to the right.

These are the options `--align-record` and `--align-shift` of that `less`, which **zup** gives to it. To stop at each line with a match, as `less` usually does, put `--align-record=1` in `LESS`, with the options you have there:

    export LESS='-R --align-record=1'

All the rest is as in any `less`. Its own manual is shown by:

    man "$(brew --prefix)/opt/zup-pager/libexec/less/share/man/man1/less.1"

Without Homebrew, **zup** uses the `less` in `PATH`. When it has no such options, the line of the match is put at the top of the screen, so the pages are cut, and `n` goes line by line, across the columns: a match at the top of the second column comes before one at the bottom of the first. To have that `less` for all uses, in place of the one of Homebrew, `brew install tecolicom/tap/less`.

Text without pages, as in a single column or with **-V**, is searched as usual.

# MARKDOWN

## Levels

**--level** and the keys ESC 0, ESC 1 and ESC 2 tell how much is done:

0
:   The source as it is.

1
:   The source in color, with all its marks and lines, and the images.

2
:   The marks are hidden, the paragraphs are joined and folded, and the tables are formatted.

Links are made hyperlinks of the terminal (OSC 8).

## Styles

**--style** tells what is done with the text. The options **--fold**, **--table** and **--refill** change each part.

| Style | Fold | Tables | Output |
|---|---|---|---|
| `nup` | yes | yes | columns and pages, to the pager |
| `pager` | yes | yes | lines, to the pager |
| `cat` | yes | yes | lines, to the standard output |
| `filter` | no | yes | the standard output |
| `raw` | no | no | the standard output |

The lines are as wide as the terminal, or as **--width**. The pager of the style `pager` is that of **--pager** or `ZUP_PAGER`, or `less`.

# IMAGES

A line of Markdown which has nothing but an image, as `![text](file)` or `<img src="file">`, has the image below it.

The file is PNG, JPEG or GIF, on the local disk. Nothing is read from the network, but a URL of a file on GitHub is read from the work tree of the Markdown file, when one of its remotes is that repository. SVG and Mermaid are not supported. The text of an image whose file is not there is shown in the color of `image_missing`.

An image is as large as in a web browser, where a character is about 8 pixels wide and 17 high; `TERM_CELLSIZE` gives another size. It is made smaller to fit in 90% of the width of the text, and in the height of a page. An image is not divided between two columns.

The images are shown when

- the terminal is iTerm2 3.7.3 or later, Ghostty, kitty, or herdr with `kitty_graphics`,

- the pager is `less` 715 or later, or there is none, and

- the output is a terminal or a pipe, not a file.

**zup** asks the terminal its name and version, and whether it takes images and reads files by their paths. It waits for the answer for a second at most, and what is typed meanwhile is lost. The answer is believed before the environment, as `TERM_PROGRAM`. The terminal is not asked under `screen` or Emacs, nor when `TERM` is `linux` or `dumb`.

A terminal which reads the files is given their paths. A JPEG or a GIF is made a PNG for this, in the directory `zup-`*UID* in `TMPDIR`, which is not removed. Other terminals, and herdr, are given the contents.

## In tmux

The images are sent through tmux to the terminal outside, which is one of those above and has to be known to tmux to take colors of 24 bits (`RGB` in `terminal-features`). `less` 632 or later is enough here.

They are sent once, before the pager starts. **zup** turns `allow-passthrough` on for its pane while it runs, and puts it back at the end. When the session is attached from another terminal, run **zup** again there.

To use the wheel of the mouse in `less` under tmux, give `--mouse` to `less`.

No images are shown in `screen`.

# STREAMING

The text of the standard input and of a command of **-e** is shown as it comes. In a single column without pages, each line is given to the pager at once. In pages, a page is given when it is full, before the end of the input. When the input stops for a second, a page which is not full is shown too, and what comes next starts on the page after it; **--no-partial** turns this off. Without a pager, and with **--output**, only full pages are written until the end.

All of the input is read first

- for Markdown,

- with a **--style** other than `nup`,

- with **-L**, with **-V**, and with **--no-paginate** in two or more columns, and

- with **--ac --pages --**, or a label given by **--ac** which has the number of all the pages.

An input which ends in the first second is shown as a file is.

While the text is shown as it comes, the number on the border is without that of all the pages, and the default pager is `less` without `--file-size`, so there is no percentage until the end. With a pager which is `less -F`, a page which is not full is followed by empty lines to the end of the screen, as `less -F` shows nothing before that.

When the pager ends first, the command of **-e** is sent SIGTERM, and SIGKILL if it has not ended a second later.

# CONFIGURATION

The first one of these files which is found is read:

    ~/.config/zup/zuprc
    ~/.config/zuprc
    ~/.zuprc

`XDG_CONFIG_HOME` is used in place of `~/.config` when it is set. The options which are always given, and options of your own, are written there:

    # always
    option default --pane-width=80 --border-style=box
    # zup --wide file
    option --wide -C3 -S100
    # zup --tab 4 file
    option --tab --ac --tabstop $<shift> --

A line which starts with `#` is a comment, and a backslash at the end of a line joins the next one. `$<shift>` is the argument after the option, which is taken away.

The default options go first, then those of `ZUP_OPTS`, then those of the command line, so that the last ones win. An option of your own is not known after a `--`, which the options of **--ac** end with.

The files of `ansicolumn`(1), as `ansicolumnrc`, are not read.

# ENVIRONMENT

## Read by zup

`ZUP_OPTS`
:   Options given before those of the command line, separated by spaces.

`ZUP_PAGER`
:   The pager. See **--pager**. `PAGER` is not read, so that it can be `zup`.

`ZUP_PAGE_PAGER`
:   The pager when the text is divided into pages, in place of `ZUP_PAGER`.

`ZUP_LESSKEY`
:   The keys for `less` with **-L** and **-V**, in place of those of **zup**. See [KEYS].

`GETOPTEX_NO_USER_SETTINGS`
:   With `1`, or a list of names with `zup` in it, the configuration file is not read.

`XDG_CONFIG_HOME`
:   The directory of the configuration file.

`COLUMNS`, `LINES`
:   The size of the terminal, when there is none to ask. The default is 80 and 24.

`TERM_BGCOLOR`
:   The color of the background, as `#000000`. It decides between the light and the dark colors.

`COLORTERM`, `NO_COLOR`
:   Colors of 24 bits are used when `COLORTERM` is `truecolor` or `24bit`, and the 256 colors otherwise. With `NO_COLOR`, the border and Markdown have no color; the highlighted code remains colored unless **--no-highlight** is given. The variables of Term::ANSIColor::Concise, as `ANSICOLOR_RGB24`, are read too.

`TERM_CELLSIZE`
:   The size of a character in pixels of an image, as `10x20`. See [IMAGES].

`TMPDIR`
:   The directory of the images made for the terminal, and of what is kept while the pager runs.

## Set for less

These are set when they are not set already:

`LESS`
:   `-R`, which colors need. If you set `LESS` yourself, put `-R` in it.

`LESSANSIENDCHARS`
:   `mK`.

`LESSUTFCHARDEF`
:   The characters of the private use areas are shown as they are. If you set it yourself, put `E000-F8FF:p,F0000-FFFFD:p,100000-10FFFD:p` in it.

`LESSKEY_CONTENT`, `LESS_LINES`
:   See [KEYS].

When images are shown, what they need is added to `LESSUTFCHARDEF`, `LESSANSIOSCCHARS` and `LESSANSIOSCALLOW`.

# EXIT STATUS

0
:   All is shown.

1
:   A file cannot be read, and the others are shown; or a command cannot be run, or a file cannot be written.

2, 255
:   An option is wrong; 255 is for those of the layout, as an unknown style of the border, or a width with no room for the columns.

With **-e**, it is the status of the command, or 128 and the number of the signal which ended it: 143 when it is stopped because the pager has ended, or 137 when it does not stop by that. The status of the pager is not told.

# EXAMPLES

    zup README.md                 # Markdown, in columns
    zup -L src/main.rs            # a row of pages, scrolled sideways
    zup -V en.txt ja.txt          # side by side
    zup -C2,2 file                # two columns and two rows
    zup -e make test              # the output of a command
    zup -p README.md              # as wide as the terminal
    zup -s cat README.md          # to the standard output
    git diff --color=always | zup

As the pager of `man`(1):

    export MANPAGER=zup MANWIDTH=80

`MANWIDTH` makes the lines of the page fit in a column, which has room for 81 with the default **--pane-width**. Without it, `man` may make them as wide as the terminal, and they are folded in the columns.

# DIFFERENCES FROM nup AND mdee

**zup** does in one command what `nup`(1) and `mdee`(1), which are written in Perl, do together. Those who know them will find these differences:

- A command is run only with **-e**; `nup man ls` is `zup -e man ls`.

- The default pager is `less --file-size`, in place of `less +Gg`.

- Output on paper and to PDF (**-T**, **-o** *file*`.pdf`), **--textconv**, the themes and **--config** of mdee, **--expand**, **--cat-v**, SVG and Mermaid are not supported. The options end with an error. **--alias** is accepted and does nothing.

- Files are colored by **zup** itself, or by `skylighting`; GNU source-highlight is not supported. Some colors are different from those of `skylighting`.

- `ansicolumnrc` is not read.

- The background of the terminal is told by `TERM_BGCOLOR` or **--mode**; the terminal is not asked.

- The last column of a pane of herdr is not used for a wider text.

# SEE ALSO

`less`(1), `skylighting`(1), `ansicolumn`(1), `nup`(1), `mdee`(1)

<https://github.com/tecolicom/zup-pager>

# AUTHOR

Kazumasa Utashiro

# COPYRIGHT

Copyright © 2026-2027 Office TECOLI, LLC and Kazumasa Utashiro.

**zup** is free software under the MIT License, <https://opensource.org/licenses/MIT>. The licenses of the libraries in it are in the file `THIRD-PARTY-LICENSES`.
