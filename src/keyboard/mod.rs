//! Everything in Tables from the keyboard: a list of every command, the list of tables, and the
//! shortcuts to look up.
//!
//! This is kept apart from the rest of the app, which asks [`App::keyboard_key`] and
//! [`App::keyboard_command`] first and otherwise works as it would without it.

pub mod commands;
mod list;
pub mod panels;
#[cfg(target_os = "linux")]
pub mod send;

use rune::{Key, KeyEvent, Tx};

use crate::app::{App, Popover};

#[derive(Default)]
pub struct Keyboard {
    /// The list of everything there is to do, while it's open.
    pub commands: Option<commands::Commands>,
    /// Whether the shortcuts are shown.
    pub shortcuts: bool,
    #[cfg(target_os = "linux")]
    pub send: send::Send,
}

impl App {
    /// Keys no text field took, before the app has them. `None` leaves one to the app.
    pub fn keyboard_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> Option<bool> {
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
        let id = match (&ev.key, ev.mods.shift) {
            (Key::Function(1), _) => "shortcuts",
            (Key::Command('k'), false) => "commands",
            (Key::Command('/'), _) => "search",
            // As a browser goes to its address.
            (Key::Command('l'), false) => "rename",
            #[cfg(target_os = "linux")]
            (Key::Command('p'), false) => "print",
            _ => return None,
        };
        Some(self.command(id, tx))
    }

    /// Runs a named command that is only here. `None` leaves one to the app.
    pub fn keyboard_command(&mut self, id: &str, tx: &mut Tx) -> Option<bool> {
        let shown = std::mem::take(&mut self.keyboard.shortcuts);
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

    /// Keeps what is being typed in a cell and closes what is open over the window.
    fn leave(&mut self, tx: &mut Tx) {
        self.popover = None;
        self.commit(tx);
    }
}
