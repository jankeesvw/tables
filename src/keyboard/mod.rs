//! Everything in Tables from the keyboard: a list of every command, the list of tables, the
//! shortcuts to look up, vim mode, and doing the last change again.
//!
//! This is kept apart from the rest of the app, which asks [`App::keyboard_key`] and
//! [`App::keyboard_command`] first and otherwise works as it would without it.

pub mod commands;
mod list;
pub mod panels;
mod repeat;
#[cfg(target_os = "linux")]
pub mod send;
mod vim;
pub mod widths;

use rune::prefs::Prefs;
use rune::{Key, KeyEvent, Tx};

use crate::app::{App, Popover, now_serial};
use crate::engine::{Pos, Rect, col_name, date};
use crate::grid;

#[derive(Default)]
pub struct Keyboard {
    /// The list of everything there is to do, while it's open.
    pub commands: Option<commands::Commands>,
    /// Whether the shortcuts are shown.
    pub shortcuts: bool,
    pub vim: vim::Vim,
    repeat: repeat::Repeat,
    #[cfg(target_os = "linux")]
    pub send: send::Send,
}

impl Keyboard {
    pub fn load(prefs: &Prefs) -> Self {
        Self {
            vim: vim::Vim::load(prefs),
            ..Self::default()
        }
    }
}

/// `Row 3`, or `Rows 3 to 5`.
fn lines<T: std::fmt::Display + PartialEq>(what: &str, a: T, b: T) -> String {
    if a == b {
        format!("{what} {a}")
    } else {
        format!("{what}s {a} to {b}")
    }
}

impl App {
    /// Keys no text field took, before the app has them. `None` leaves one to the app.
    pub fn keyboard_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> Option<bool> {
        self.keyboard.vim.drop_put();
        if self.keyboard.commands.is_some() {
            match ev.key {
                Key::Escape | Key::Command('k') => self.close_commands(tx),
                Key::Command(c @ ('/' | 'l')) => {
                    self.close_commands(tx);
                    return Some(self.command(if c == '/' { "search" } else { "rename" }, tx));
                }
                _ => {}
            }
            return Some(true);
        }
        if self.shortcuts_key(ev) {
            return Some(true);
        }
        let typing = tx.text_focused() || self.editing.is_some();
        let id = match (&ev.key, ev.mods.shift) {
            (Key::Function(1), _) => "shortcuts",
            (Key::Command('k'), false) => "commands",
            (Key::Command('/'), _) => "search",
            // As a browser goes to its address.
            (Key::Command('l'), false) => "rename",
            #[cfg(target_os = "linux")]
            (Key::Command('p'), false) => "print",
            (Key::Command(';'), _) if !typing => "today",
            (Key::Command(c), shift) if !typing => {
                return self.vim_command(*c, shift, tx).then_some(true);
            }
            (Key::Command(_), _) => return None,
            _ => return (!typing && self.vim_key(ev, tx)).then_some(true),
        };
        Some(self.command(id, tx))
    }

    /// Runs a named command that is only here. `None` leaves one to the app.
    pub fn keyboard_command(&mut self, id: &str, tx: &mut Tx) -> Option<bool> {
        let shown = std::mem::take(&mut self.keyboard.shortcuts);
        if let Some(known) = self.repeatable(id, tx) {
            return Some(known);
        }
        match id {
            "commands" => self.toggle_commands(tx),
            "shortcuts" => {
                self.popover = None;
                if tx.text_focused() {
                    self.commit(tx);
                    tx.blur();
                }
                self.keyboard.shortcuts = !shown;
            }
            "copy" | "cut" => {
                self.keyboard.vim.copied();
                return None;
            }
            "paste" => {
                self.keyboard.vim.drop_put();
                return None;
            }
            "vim" => {
                self.leave(tx);
                self.toggle_vim();
            }
            "repeat" => {
                self.leave(tx);
                self.repeat(None, tx);
            }
            "select-rows" | "select-cols" | "format-rows" | "format-cols" => {
                self.leave(tx);
                self.whole(id, tx);
            }
            "fit-cols" => {
                self.leave(tx);
                self.fit(self.sel().rect(), tx);
            }
            "fit-all" => {
                self.leave(tx);
                let (cols, _) = self.sheet().used();
                self.fit(Rect::new(Pos::new(0, 0), Pos::new(cols.max(1) - 1, 0)), tx);
            }
            "today" => {
                self.leave(tx);
                let at = self.sel().active;
                if let Some(day) = date::display(now_serial().floor()) {
                    self.change(tx, |s| s.enter(at, &day));
                }
            }
            "search" => {
                self.leave(tx);
                self.sidebar = true;
                let end = self.search.text.len();
                self.search.set_selection(0, end);
                tx.focus_when_shown("search", false);
            }
            "list" => {
                self.leave(tx);
                self.sidebar = true;
                self.showing_deleted = false;
                self.focus_list(tx);
            }
            "rename" => {
                self.leave(tx);
                let end = self.title.text.len();
                self.title.set_selection(0, end);
                tx.focus("title", false);
            }
            "text-color" | "fill-color" => {
                self.leave(tx);
                (self.more_colors, self.over_color) = (false, None);
                self.popover = Some(if id == "fill-color" {
                    Popover::Fill
                } else {
                    Popover::TextColor
                });
            }
            #[cfg(target_os = "linux")]
            "print" => {
                self.leave(tx);
                self.print();
            }
            _ => return self.keyboard_choice(id.split_once(':')?, tx),
        }
        Some(true)
    }

    /// Runs a command that says what it is for after a colon.
    fn keyboard_choice(&mut self, (id, of): (&str, &str), tx: &mut Tx) -> Option<bool> {
        match id {
            "open" => {
                self.leave(tx);
                self.showing_deleted = false;
                self.select_doc(of, tx);
                tx.blur();
            }
            "goto" => {
                let r = commands::cells(of)?;
                self.leave(tx);
                self.select(r.min, r.max);
                grid::reveal(self, self.sel().active, tx);
            }
            "text-color" | "fill-color" => {
                self.leave(tx);
                self.tint(id == "fill-color", of.to_string().try_into().ok(), tx);
            }
            #[cfg(not(target_arch = "wasm32"))]
            "place" => {
                self.leave(tx);
                self.pick_place(of, tx);
            }
            #[cfg(target_os = "linux")]
            "send" => {
                self.leave(tx);
                self.send_to(of);
            }
            _ => return None,
        }
        Some(true)
    }

    /// Selects the whole rows or columns the selection is in, and offers to format them.
    fn whole(&mut self, id: &str, tx: &mut Tx) {
        let r = self.sel().rect();
        let last = Pos::new(self.sheet().cols() - 1, self.sheet().rows() - 1);
        let (to, name) = if id.ends_with("rows") {
            let to = Rect::new(Pos::new(0, r.min.row), Pos::new(last.col, r.max.row));
            (to, lines("Row", r.min.row + 1, r.max.row + 1))
        } else {
            let to = Rect::new(Pos::new(r.min.col, 0), Pos::new(r.max.col, last.row));
            (
                to,
                lines("Column", col_name(r.min.col), col_name(r.max.col)),
            )
        };
        self.select(to.min, to.max);
        if id.starts_with("format") {
            self.format_commands(format!("Format {name}"), tx);
        }
    }

    /// Keeps what is being typed in a cell and closes what is open over the window.
    fn leave(&mut self, tx: &mut Tx) {
        self.popover = None;
        self.commit(tx);
    }
}
