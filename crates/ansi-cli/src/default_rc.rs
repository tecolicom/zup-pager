//! The definitions App::ansicolumn::default has.

/// The options of App::ansicolumn::default
pub const ANSICOLUMN: &str = "\
option --board-color --bs=inner-box --cm=BORDER=Z$<2>,TEXT=$<shift>/$<shift>

option --white-board --board-color 000 L24
option --black-board --board-color 555 L05
option --green-board --board-color 555 (30,77,43)
option --slate-board --board-color 555 <dark_slategray>
";
