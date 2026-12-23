//! Vim mode: moving around the cells and changing them with vim's keys, for those who turn it on.
//!
//! A cell is to these keys what a character is to vim's, and a row what a line is. Text goes into
//! a cell only once it is opened, and Escape keeps what was typed.

use rune::prefs::Prefs;
use rune::{Key, KeyEvent, Tx};

use crate::app::{App, Clip};
use crate::edit::Place;
use crate::engine::{Pos, Rect, Splice};
use crate::grid;
use crate::keyboard::repeat::{Act, Shape};
use crate::store::Selection;

/// Where the choice is kept.
const PREF: &str = "vim";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Normal,
    /// Selecting cells, or whole rows, from the anchor to the cursor.
    Cells,
    Rows,
}

#[derive(Default)]
pub struct Vim {
    pub on: bool,
    mode: Mode,
    anchor: Pos0,
    cursor: Pos0,
    /// The number being typed.
    count: Option<u32>,
    /// `d`, `y` or `c` waiting for how far it goes, and the number typed before it.
    operator: Option<(char, Option<u32>)>,
    /// A `g` waiting for the next key.
    g: bool,
    /// Whether what is on the clipboard was copied as whole rows, to go in as rows.
    rows: bool,
    /// Whether the cells it came from are no longer outlined.
    pub unmarked: bool,
    /// A `p` waiting for the clipboard, and whether it was `P`.
    put: Option<bool>,
}

/// A position that starts at A1.
#[derive(Clone, Copy)]
struct Pos0(Pos);

impl Default for Pos0 {
    fn default() -> Self {
        Self(Pos::new(0, 0))
    }
}

/// What an operator takes when a motion follows it.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// The cells up to where the motion lands, or through it.
    Before,
    Through,
    Rows,
}

impl Vim {
    pub fn load(prefs: &Prefs) -> Self {
        Self {
            on: prefs.get(PREF).unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Something was copied without vim's keys.
    pub fn copied(&mut self) {
        (self.rows, self.unmarked) = (false, false);
    }

    /// Whatever is pasted next isn't for an earlier `p`, which an empty clipboard never answers.
    pub fn drop_put(&mut self) {
        self.put = None;
    }

    fn waiting(&self) -> bool {
        self.count.is_some() || self.operator.is_some() || self.g
    }

    fn drop_waiting(&mut self) {
        (self.count, self.operator, self.g) = (None, None, false);
    }
}

/// Whether text from the system clipboard is this. Its line endings may come back changed.
fn holds(clip: &Clip, text: &str) -> bool {
    text.replace("\r\n", "\n").trim_end_matches('\n') == clip.text.trim_end_matches('\n')
}

fn is_rows(app: &App, r: Rect) -> bool {
    r.cols() == app.sheet().cols()
}

impl App {
    pub fn toggle_vim(&mut self) {
        self.keyboard.vim = Vim {
            on: !self.keyboard.vim.on,
            ..Vim::default()
        };
        self.prefs.set(PREF, &self.keyboard.vim.on).ok();
    }

    /// The mode and the keys waiting for more, as vim shows them.
    pub fn vim_status(&self) -> Option<String> {
        if !self.keyboard.vim.on {
            return None;
        }
        let mode = match self.vim_mode() {
            _ if self.editing.is_some() => "INSERT",
            Mode::Normal => "NORMAL",
            Mode::Cells => "VISUAL",
            Mode::Rows => "VISUAL LINE",
        };
        let number = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        let mut waiting = String::new();
        if let Some((operator, count)) = self.keyboard.vim.operator {
            waiting = format!("{}{operator}", number(count));
        }
        waiting += &number(self.keyboard.vim.count);
        if self.keyboard.vim.g {
            waiting.push('g');
        }
        Some(if waiting.is_empty() {
            mode.into()
        } else {
            format!("{waiting}  {mode}")
        })
    }

    /// The mode, unless something else has changed the selection since.
    fn vim_mode(&self) -> Mode {
        if self.keyboard.vim.mode != Mode::Normal && self.sel() == self.visual() {
            self.keyboard.vim.mode
        } else {
            Mode::Normal
        }
    }

    fn visual(&self) -> Selection {
        let (a, b) = (self.keyboard.vim.anchor.0, self.keyboard.vim.cursor.0);
        if self.keyboard.vim.mode == Mode::Rows {
            let last = self.sheet().cols() - 1;
            Selection {
                active: Pos::new(0, a.row),
                far: Pos::new(last, b.row),
            }
        } else {
            Selection { active: a, far: b }
        }
    }

    pub fn vim_cursor(&self) -> Pos {
        if self.vim_mode() == Mode::Normal {
            self.sel().active
        } else {
            self.keyboard.vim.cursor.0
        }
    }

    fn vim_go(&mut self, to: Pos, tx: &mut Tx) {
        if self.vim_mode() == Mode::Normal {
            self.keyboard.vim.mode = Mode::Normal;
            self.select(to, to);
        } else {
            self.keyboard.vim.cursor = Pos0(to);
            let sel = self.visual();
            self.select(sel.active, sel.far);
        }
        self.tab_from = None;
        grid::reveal(self, to, tx);
    }

    pub fn vim_normal(&mut self, at: Pos, tx: &mut Tx) {
        self.keyboard.vim.mode = Mode::Normal;
        self.vim_go(at, tx);
    }

    /// Control with a letter, where vim has another use for it. Returns whether it did.
    pub fn vim_command(&mut self, c: char, shift: bool, tx: &mut Tx) -> bool {
        if !self.keyboard.vim.on || shift || self.editing.is_some() {
            return false;
        }
        let half = ((self.viewport[3] - grid::HEAD_H) / grid::ROW_H / 2.0).max(1.0) as i32;
        let rows = match c {
            'd' => half,
            'u' => -half,
            'r' => {
                self.keyboard.vim.drop_waiting();
                return self.command("redo", tx);
            }
            _ => return false,
        };
        self.keyboard.vim.drop_waiting();
        let to = grid::step(self.sheet(), self.vim_cursor(), (0, rows));
        self.vim_go(to, tx);
        true
    }

    /// Keys for the cells in vim mode. False leaves a key to what it does without it.
    pub fn vim_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if !self.keyboard.vim.on || self.popover.is_some() {
            return false;
        }
        self.keyboard.vim.mode = self.vim_mode();
        let mods = ev.mods;
        let key = match &ev.key {
            Key::Text(t) if !mods.cmd && !mods.ctrl && !mods.alt => t.as_str(),
            Key::Escape => return self.vim_escape(tx),
            Key::Enter if !mods.shift => {
                self.keyboard.vim.drop_waiting();
                self.vim_edit(self.vim_cursor(), false, tx);
                return true;
            }
            // As without vim mode, and the clipboard stays as it is.
            Key::Backspace | Key::Delete => {
                self.keyboard.vim.drop_waiting();
                let at = self.vim_cursor();
                self.command("clear", tx);
                if self.keyboard.vim.mode != Mode::Normal {
                    self.vim_normal(at, tx);
                }
                return true;
            }
            Key::Left if !mods.shift && !mods.cmd => "h",
            Key::Down if !mods.shift && !mods.cmd => "j",
            Key::Up if !mods.shift && !mods.cmd => "k",
            Key::Right if !mods.shift && !mods.cmd => "l",
            _ => {
                self.keyboard.vim.drop_waiting();
                return false;
            }
        };
        if let Ok(digit) = key.parse::<u32>()
            && digit < 10
            && (digit > 0 || self.keyboard.vim.count.is_some())
        {
            let count = self.keyboard.vim.count.unwrap_or(0) * 10 + digit;
            self.keyboard.vim.count = Some(count.min(crate::engine::refs::MAX_ROWS));
            return true;
        }
        if key == "g" && !self.keyboard.vim.g {
            self.keyboard.vim.g = true;
            return true;
        }
        let key = match (self.keyboard.vim.g, key) {
            (true, "g") => "gg",
            (true, _) => "",
            (false, key) => key,
        };
        let (count, operator) = (self.keyboard.vim.count, self.keyboard.vim.operator);
        self.keyboard.vim.drop_waiting();
        let at = self.vim_cursor();
        if let Some((operator, before)) = operator {
            let count = match (before, count) {
                (Some(a), Some(b)) => Some(a.saturating_mul(b).min(crate::engine::refs::MAX_ROWS)),
                (a, b) => a.or(b),
            };
            let taken = self.vim_taken(operator, key, count, at);
            if let Some(r) = taken {
                self.vim_change(operator, r, tx);
                if operator != 'y' {
                    self.note(Act::Keys(Some(operator), key.into(), count));
                }
            }
            return true;
        }
        if let Some((to, _)) = self.vim_motion(key, count, at) {
            self.vim_go(to, tx);
            return true;
        }
        self.vim_action(key, count, at, tx);
        true
    }

    /// The cells an operator is for: a motion's, or whole rows when its key is pressed twice.
    fn vim_taken(&self, operator: char, key: &str, count: Option<u32>, at: Pos) -> Option<Rect> {
        if key.chars().eq([operator]) {
            Some(self.rows_from(at, count.unwrap_or(1)))
        } else {
            self.vim_reach(key, count, at)
        }
    }

    /// Does what earlier keys did, from here.
    pub fn vim_again(
        &mut self,
        operator: Option<char>,
        key: &str,
        count: Option<u32>,
        tx: &mut Tx,
    ) {
        let at = self.vim_cursor();
        self.vim_normal(at, tx);
        match operator {
            None => self.vim_action(key, count, at, tx),
            Some(operator) => {
                if let Some(r) = self.vim_taken(operator, key, count, at) {
                    self.vim_change(operator, r, tx);
                }
            }
        }
    }

    fn vim_escape(&mut self, tx: &mut Tx) -> bool {
        if self.keyboard.vim.waiting() {
            self.keyboard.vim.drop_waiting();
        } else if self.keyboard.vim.mode != Mode::Normal || !self.sel().rect().is_single() {
            self.vim_normal(self.vim_cursor(), tx);
        } else if self.clip.is_some() && !self.keyboard.vim.unmarked {
            // It can still be put somewhere.
            self.keyboard.vim.unmarked = true;
        } else if self.showing_deleted {
            return false;
        } else if self.sidebar {
            // Nothing left to leave here, so on to the list.
            self.focus_list(tx);
        }
        true
    }

    fn vim_action(&mut self, key: &str, count: Option<u32>, at: Pos, tx: &mut Tx) {
        let rect = self.sel().rect();
        let selected = self.keyboard.vim.mode != Mode::Normal || !rect.is_single();
        let n = count.unwrap_or(1);
        let act = match key {
            "d" | "x" | "c" | "s" if selected => {
                let operator = if matches!(key, "d" | "x") { 'd' } else { 'c' };
                Some(Act::Area(operator, Shape::of(self.sheet(), rect)))
            }
            "O" if at.row == 0 => None,
            "o" | "O" if self.keyboard.vim.mode != Mode::Normal => None,
            "x" | "s" | "D" | "C" | "S" | "p" | "P" | "i" | "a" | "I" | "A" | "o" | "O" => {
                Some(Act::Keys(None, key.into(), count))
            }
            _ => None,
        };
        match key {
            "." => self.repeat(count, tx),
            "v" | "V" => {
                let mode = if key == "v" { Mode::Cells } else { Mode::Rows };
                if self.keyboard.vim.mode == mode {
                    return self.vim_normal(at, tx);
                }
                if self.keyboard.vim.mode == Mode::Normal {
                    let sel = self.sel();
                    (self.keyboard.vim.anchor, self.keyboard.vim.cursor) =
                        (Pos0(sel.active), Pos0(sel.far));
                }
                self.keyboard.vim.mode = mode;
                let sel = self.visual();
                self.select(sel.active, sel.far);
            }
            "o" | "O" if self.keyboard.vim.mode != Mode::Normal => {
                std::mem::swap(&mut self.keyboard.vim.anchor, &mut self.keyboard.vim.cursor);
                let sel = self.visual();
                self.select(sel.active, sel.far);
                grid::reveal(self, self.keyboard.vim.cursor.0, tx);
            }
            "d" | "x" | "y" | "c" | "s" if selected => {
                let operator = match key {
                    "x" => 'd',
                    "s" => 'c',
                    _ => key.chars().next().unwrap_or('d'),
                };
                self.vim_change(operator, rect, tx);
            }
            "d" | "y" | "c" => {
                self.keyboard.vim.operator = key.chars().next().map(|c| (c, count));
            }
            "x" | "s" => {
                let end = grid::step(self.sheet(), at, (n as i32 - 1, 0));
                let operator = if key == "x" { 'd' } else { 'c' };
                self.vim_change(operator, Rect::new(at, end), tx);
            }
            "D" | "C" => {
                let end = Pos::new(self.row_ends(at.row).1.max(at.col), at.row);
                let operator = if key == "D" { 'd' } else { 'c' };
                self.vim_change(operator, Rect::new(at, end), tx);
            }
            "Y" | "S" => {
                let operator = if key == "Y" { 'y' } else { 'c' };
                self.vim_change(operator, self.rows_from(at, n), tx);
            }
            "p" | "P" => {
                self.keyboard.vim.mode = Mode::Normal;
                self.keyboard.vim.put = Some(key == "P");
                tx.request_paste();
            }
            "u" => {
                for _ in 0..n.min(200) {
                    self.command("undo", tx);
                }
                self.vim_normal(self.sel().active, tx);
            }
            "i" => self.vim_edit(at, true, tx),
            "a" => self.vim_edit(at, false, tx),
            "I" => self.vim_edit(Pos::new(self.row_ends(at.row).0, at.row), true, tx),
            "A" => self.vim_edit(Pos::new(self.row_ends(at.row).1, at.row), false, tx),
            "o" => self.vim_edit(grid::step(self.sheet(), at, (0, 1)), false, tx),
            "O" if at.row > 0 => self.vim_edit(Pos::new(at.col, at.row - 1), false, tx),
            "/" => {
                self.command("search", tx);
            }
            ":" => {
                self.command("commands", tx);
            }
            "?" => {
                self.command("shortcuts", tx);
            }
            _ => {}
        }
        if let Some(act) = act {
            self.note(act);
        }
    }

    fn vim_edit(&mut self, at: Pos, start: bool, tx: &mut Tx) {
        self.vim_normal(at, tx);
        // In an empty cell the arrows finish the entry, as when typing over one.
        let empty = self.sheet().input(at).is_empty();
        self.begin_edit(Place::Cell, empty.then_some(""), tx);
        if start {
            self.input.set_caret(0);
        }
    }

    /// The end of the run of filled cells from here, or where the next one starts.
    fn edge(&self, from: Pos, step: (i32, i32)) -> Pos {
        let sheet = self.sheet();
        let filled = |p: Pos| !sheet.input(p).is_empty();
        let mut p = grid::step(sheet, from, step);
        let within = filled(from) && filled(p);
        loop {
            let next = grid::step(sheet, p, step);
            if next == p || (within && !filled(next)) || (!within && filled(p)) {
                return p;
            }
            p = next;
        }
    }

    /// The first and last columns with something in a row, or the first column of an empty one.
    fn row_ends(&self, row: u32) -> (u32, u32) {
        let filled = |p: &Pos| p.row == row && !self.sheet().input(*p).is_empty();
        let mut cols = self.sheet().cells().keys().filter(|p| filled(p));
        let first = cols.next().map_or(0, |p| p.col);
        (first, cols.next_back().map_or(first, |p| p.col))
    }

    fn rows_from(&self, at: Pos, n: u32) -> Rect {
        let sheet = self.sheet();
        let end = grid::step(sheet, at, (0, n as i32 - 1));
        Rect::new(
            Pos::new(0, at.row),
            Pos::new(sheet.cols() - 1, end.row.max(at.row)),
        )
    }

    /// The nth filled cell after or before one, reading along the rows.
    fn nth_filled(&self, at: Pos, n: u32, back: bool) -> Pos {
        let sheet = self.sheet();
        let place = |p: &Pos| (p.row, p.col);
        let mut cells: Vec<(u32, u32)> = (sheet.cells().keys())
            .filter(|p| !sheet.input(**p).is_empty())
            .map(place)
            .filter(|p| {
                if back {
                    *p < place(&at)
                } else {
                    *p > place(&at)
                }
            })
            .collect();
        cells.sort_unstable();
        if back {
            cells.reverse();
        }
        let nth = cells.get(n as usize - 1).or(cells.last());
        nth.map_or(at, |(row, col)| Pos::new(*col, *row))
    }

    /// Where a motion goes from a cell.
    fn vim_motion(&self, key: &str, count: Option<u32>, at: Pos) -> Option<(Pos, Reach)> {
        let sheet = self.sheet();
        let n = count.unwrap_or(1).max(1);
        let by = |dc: i32, dr: i32| grid::step(sheet, at, (dc * n as i32, dr * n as i32));
        let edge = |step| (0..n.min(1000)).fold(at, |p, _| self.edge(p, step));
        let row = |default: u32| {
            let row = count.map_or(default, |n| n.max(1) - 1);
            Pos::new(at.col, row.min(sheet.rows() - 1))
        };
        Some(match key {
            "h" => (by(-1, 0), Reach::Before),
            "l" | " " => (by(1, 0), Reach::Before),
            "j" => (by(0, 1), Reach::Rows),
            "k" => (by(0, -1), Reach::Rows),
            "0" => (Pos::new(0, at.row), Reach::Before),
            "^" | "_" => (Pos::new(self.row_ends(at.row).0, at.row), Reach::Before),
            "$" => (Pos::new(self.row_ends(at.row).1, at.row), Reach::Through),
            "w" | "W" => (self.nth_filled(at, n, false), Reach::Before),
            "b" | "B" => (self.nth_filled(at, n, true), Reach::Before),
            "e" | "E" => (edge((1, 0)), Reach::Through),
            "}" => (edge((0, 1)), Reach::Rows),
            "{" => (edge((0, -1)), Reach::Rows),
            "gg" => (row(0), Reach::Rows),
            "G" => (row(sheet.used().1.max(1) - 1), Reach::Rows),
            _ => return None,
        })
    }

    /// The cells between here and where a motion goes.
    fn vim_reach(&self, key: &str, count: Option<u32>, at: Pos) -> Option<Rect> {
        let (to, reach) = self.vim_motion(key, count, at)?;
        let forward = (to.row, to.col) > (at.row, at.col);
        let last = self.sheet().cols() - 1;
        Some(match reach {
            Reach::Rows => Rect::new(
                Pos::new(0, at.row.min(to.row)),
                Pos::new(last, at.row.max(to.row)),
            ),
            // Past the last filled cell there is nothing to go through.
            Reach::Through => Rect::new(at, Pos::new(to.col.max(at.col), at.row)),
            // The next word may be rows away. This stops with the row, as vim does.
            Reach::Before if to.row != at.row && forward => {
                Rect::new(at, Pos::new(self.row_ends(at.row).1.max(at.col), at.row))
            }
            Reach::Before if forward => Rect::new(at, Pos::new(to.col - 1, at.row)),
            Reach::Before if to == at && matches!(key, "w" | "W" | "l" | " ") => Rect::new(at, at),
            Reach::Before if to == at => return None,
            Reach::Before => {
                let from = if to.row == at.row { to.col } else { 0 };
                Rect::new(
                    Pos::new(from, at.row),
                    Pos::new(at.col.checked_sub(1)?, at.row),
                )
            }
        })
    }

    /// Deletes, copies or changes cells. Whole rows go, where cells are only cleared.
    pub fn vim_change(&mut self, operator: char, r: Rect, tx: &mut Tx) {
        let rows = is_rows(self, r);
        let at = if rows {
            Pos::new(self.vim_cursor().col, r.min.row)
        } else {
            r.min
        };
        self.keyboard.vim.mode = Mode::Normal;
        self.select(r.min, r.max);
        let empty = r.is_single() && self.sheet().input(r.min).is_empty();
        // An empty cell isn't worth losing the clipboard for.
        if operator != 'c' && !empty {
            self.command("copy", tx);
            self.keyboard.vim.rows = rows;
            self.keyboard.vim.unmarked = operator != 'y';
        }
        match operator {
            'd' if rows => {
                self.command("delete-rows", tx);
            }
            'd' => {
                self.command("clear", tx);
            }
            'c' => {
                if !r.is_single() {
                    self.command("clear", tx);
                }
                self.vim_normal(r.min, tx);
                return self.begin_edit(Place::Cell, Some(""), tx);
            }
            _ => {}
        }
        self.vim_normal(at, tx);
    }

    /// What `p` does with the clipboard: copied rows go in as rows of their own, below or above.
    /// Returns whether it was for this.
    pub fn vim_put(&mut self, text: &str, tx: &mut Tx) -> bool {
        let Some(above) = self.keyboard.vim.put.take() else {
            return false;
        };
        let at = self.sel().active;
        let rows = self.keyboard.vim.rows;
        let copied = self.clip.as_ref().filter(|c| rows && holds(c, text));
        let Some(count) = copied.map(|c| c.rect.rows()) else {
            self.paste(text, tx);
            self.vim_normal(self.sel().rect().min, tx);
            return true;
        };
        let row = if above { at.row } else { at.row + 1 };
        // Making room and filling it is one step to undo.
        self.as_one(tx, |s, tx| {
            s.change(tx, |sheet| {
                sheet.splice(Splice {
                    cols: false,
                    at: row,
                    count: i64::from(count),
                });
            });
            s.select(Pos::new(0, row), Pos::new(0, row));
            s.paste(text, tx);
        });
        self.vim_normal(Pos::new(at.col, row), tx);
        true
    }
}
