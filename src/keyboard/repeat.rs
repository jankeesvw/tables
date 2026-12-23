//! Doing the last change again somewhere else, as vim's `.` does.

use rune::{TextEdit, Tx};

use crate::app::{App, UNDO_LIMIT};
use crate::edit::Place;
use crate::engine::parse::shift_input;
use crate::engine::{HAlign, Pos, Rect, Sheet, Tint};

/// How much a change was for, so it can be for as much elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// `None` is all there are.
    cols: Option<u32>,
    rows: Option<u32>,
}

impl Shape {
    pub fn of(sheet: &Sheet, r: Rect) -> Self {
        Self {
            cols: (r.cols() < sheet.cols()).then_some(r.cols()),
            rows: (r.rows() < sheet.rows()).then_some(r.rows()),
        }
    }

    fn at(self, sheet: &Sheet, p: Pos) -> Rect {
        let span = |at: u32, n: Option<u32>, all: u32| match n {
            Some(n) => (at, (at + n - 1).min(all - 1)),
            None => (0, all - 1),
        };
        let (left, right) = span(p.col, self.cols, sheet.cols());
        let (top, bottom) = span(p.row, self.rows, sheet.rows());
        Rect::new(Pos::new(left, top), Pos::new(right, bottom))
    }
}

#[derive(Clone, Debug)]
pub enum Act {
    /// A command, and what it turned on or off.
    Command(String, Shape, Option<Turned>),
    /// Vim's keys: an operator, the motion or command, and a count.
    Keys(Option<char>, String, Option<u32>),
    /// A vim operator on a selection.
    Area(char, Shape),
    /// Typing in a cell.
    Edit,
}

#[derive(Clone, Copy, Debug)]
pub enum Turned {
    Bold(bool),
    Italic(bool),
    Align(Option<HAlign>),
}

/// What was typed, and where next to what the cell held.
#[derive(Clone, Debug)]
enum Typed {
    Before(String),
    After(String),
    /// All of it, and the cell it was in, for a formula to move from.
    Whole(String, Pos),
}

#[derive(Default)]
pub struct Repeat {
    last: Option<(Act, Option<Typed>)>,
    /// What opened the cell being edited.
    opened: Option<Act>,
    /// Changes made while repeating one aren't new ones.
    busy: bool,
    /// Whether a command that is remembered is running.
    within: bool,
}

/// Whether a command can make numbers longer.
fn lengthens(id: &str) -> bool {
    matches!(
        id,
        "clear-style"
            | "bold"
            | "auto"
            | "number"
            | "currency"
            | "percent"
            | "date"
            | "text"
            | "more-decimals"
            | "fewer-decimals"
    )
}

/// Whether a command changes cells, so there is something to do again.
fn changes(id: &str) -> bool {
    matches!(
        id.split_once(':').map_or(id, |(id, _)| id),
        "clear"
            | "clear-style"
            | "bold"
            | "italic"
            | "left"
            | "center"
            | "right"
            | "auto"
            | "number"
            | "currency"
            | "percent"
            | "date"
            | "text"
            | "more-decimals"
            | "fewer-decimals"
            | "row-above"
            | "row-below"
            | "col-left"
            | "col-right"
            | "delete-rows"
            | "delete-cols"
            | "sort-up"
            | "sort-down"
            | "fill-down"
            | "fill-right"
            | "fit-cols"
            | "fit-all"
            | "today"
            | "sum"
            | "average"
            | "count"
            | "min"
            | "max"
    )
}

impl App {
    /// Runs a command that changes cells, and remembers it.
    pub fn repeatable(&mut self, id: &str, tx: &mut Tx) -> Option<bool> {
        if self.keyboard.repeat.within || !changes(id) {
            return None;
        }
        self.keyboard.repeat.within = true;
        let shape = Shape::of(self.sheet(), self.sel().rect());
        let known = if lengthens(id) {
            self.commit(tx);
            self.widening(tx, |s, tx| s.command(id, tx))
        } else {
            self.command(id, tx)
        };
        self.keyboard.repeat.within = false;
        if known {
            self.note_command(id, shape);
        }
        Some(known)
    }

    pub fn note_command(&mut self, id: &str, shape: Shape) {
        let style = self.style();
        let turned = match id {
            "bold" => Some(Turned::Bold(style.bold)),
            "italic" => Some(Turned::Italic(style.italic)),
            "left" | "center" | "right" => Some(Turned::Align(style.align)),
            _ => None,
        };
        // A sort by a column is by the one it is repeated in.
        let id = match id.split_once(':') {
            Some((way @ ("sort-up" | "sort-down"), _)) => way,
            _ => id,
        };
        self.note(Act::Command(id.into(), shape, turned));
    }

    /// A column was fitted with the pointer.
    pub fn note_fit(&mut self, col: u32) {
        let one = Rect::cell(Pos::new(col, 0));
        self.note_command("fit-cols", Shape::of(self.sheet(), one));
    }

    /// The selection was coloured.
    pub fn note_tint(&mut self, fill: bool, tint: Option<Tint>) {
        let part = if fill { "fill-color" } else { "text-color" };
        let name = tint.map(Tint::name).unwrap_or_default();
        let shape = Shape::of(self.sheet(), self.sel().rect());
        self.note_command(&format!("{part}:{name}"), shape);
    }

    /// Remembers a change. One that opened a cell is finished when the cell is left.
    pub fn note(&mut self, act: Act) {
        if self.keyboard.repeat.busy {
        } else if self.editing.is_some() {
            self.keyboard.repeat.opened = Some(act);
        } else {
            self.keyboard.repeat.last = Some((act, None));
        }
    }

    /// A cell is being opened, by nothing in particular until told otherwise.
    pub fn note_open(&mut self) {
        self.keyboard.repeat.opened = None;
    }

    /// A cell is being left with `new` in it, which it doesn't hold yet.
    pub fn note_edit(&mut self, at: Pos, new: &str) {
        let old = self.sheet().input(at).to_string();
        let act = self.keyboard.repeat.opened.take().unwrap_or(Act::Edit);
        if self.keyboard.repeat.busy || (matches!(act, Act::Edit | Act::Command(..)) && old == new)
        {
            return;
        }
        let key = match &act {
            Act::Keys(None, key, _) => key.as_str(),
            _ => "",
        };
        let typed = match key {
            "i" | "I" => new.strip_suffix(&*old).map(|t| Typed::Before(t.into())),
            "a" | "A" | "o" | "O" => new.strip_prefix(&*old).map(|t| Typed::After(t.into())),
            _ => None,
        };
        let typed = typed.unwrap_or_else(|| Typed::Whole(new.into(), at));
        // A total's formula says all there is to it.
        let act = if matches!(act, Act::Command(..)) {
            Act::Edit
        } else {
            act
        };
        self.keyboard.repeat.last = Some((act, Some(typed)));
    }

    /// Does the last change again, from the active cell or on what is selected.
    pub fn repeat(&mut self, count: Option<u32>, tx: &mut Tx) {
        let Some((act, typed)) = self.keyboard.repeat.last.clone() else {
            return;
        };
        self.keyboard.repeat.busy = true;
        self.as_one(tx, |s, tx| {
            s.act_again(act, count, tx);
            if let (Some(e), Some(typed)) = (&s.editing, typed) {
                let held = s.sheet().input(e.pos);
                let text = match typed {
                    Typed::Before(t) => format!("{t}{held}"),
                    Typed::After(t) => format!("{held}{t}"),
                    Typed::Whole(t, from) if t.starts_with('=') => shift_input(
                        &t,
                        i64::from(e.pos.col) - i64::from(from.col),
                        i64::from(e.pos.row) - i64::from(from.row),
                    ),
                    Typed::Whole(t, _) => t,
                };
                s.input = TextEdit::new(text);
                s.commit(tx);
            }
        });
        self.keyboard.repeat.busy = false;
    }

    fn act_again(&mut self, act: Act, count: Option<u32>, tx: &mut Tx) {
        let at = self.vim_cursor();
        match act {
            Act::Command(id, shape, turned) => {
                if self.sel().rect().is_single() {
                    let r = shape.at(self.sheet(), at);
                    self.select(r.min, r.max);
                }
                match turned {
                    // On where it is on already, not off.
                    Some(Turned::Bold(on)) => {
                        self.widening(tx, |s, tx| s.restyle(tx, |st| st.bold = on));
                    }
                    Some(Turned::Italic(on)) => self.restyle(tx, |st| st.italic = on),
                    Some(Turned::Align(to)) => self.restyle(tx, |st| st.align = to),
                    None => {
                        self.command(&id, tx);
                    }
                }
                if self.editing.is_none() {
                    self.vim_normal(at, tx);
                }
            }
            Act::Keys(operator, key, n) => self.vim_again(operator, &key, count.or(n), tx),
            Act::Area(operator, shape) => {
                let r = shape.at(self.sheet(), at);
                self.vim_change(operator, r, tx);
            }
            Act::Edit => {
                self.vim_normal(at, tx);
                self.begin_edit(Place::Cell, None, tx);
            }
        }
    }

    /// Makes several changes to the open table one step to undo.
    pub fn as_one<T>(&mut self, tx: &mut Tx, f: impl FnOnce(&mut Self, &mut Tx) -> T) -> T {
        let mut undo = std::mem::take(&mut self.doc_mut().undo);
        let done = f(self, tx);
        let doc = self.doc_mut();
        undo.extend(doc.undo.drain(..).next());
        if undo.len() > UNDO_LIMIT {
            undo.remove(0);
        }
        doc.undo = undo;
        done
    }
}
