//! Keys for the list of tables.

use rune::{Key, KeyEvent, Tx};

use crate::app::App;
use crate::ui;

/// The key of a table's row in the list.
pub fn row_key(id: &str) -> String {
    format!("table-{id}")
}

/// Opens the menu of a deleted table under its row.
fn deleted_options(id: &str, tx: &mut Tx) {
    let row = row_key(id);
    let id = id.to_string();
    tx.popup_menu(ui::deleted_menu(), row, move |s: &mut App, picked, tx| {
        ui::deleted_pick(s, &id, picked, tx);
    });
}

impl App {
    /// The table whose row in the list has the keyboard.
    pub fn list_cursor(&self, tx: &Tx) -> Option<String> {
        let id = tx.focused()?.strip_prefix("table-")?;
        self.listed().find(|d| d.id == id).map(|d| d.id.clone())
    }

    /// Gives the keyboard to the list, on the open table where the search has it.
    pub fn focus_list(&mut self, tx: &mut Tx) {
        let open = &self.doc().id;
        let row = (self.listed().find(|d| d.id == *open))
            .or_else(|| self.listed().next())
            .map(|d| row_key(&d.id));
        match row {
            Some(key) => {
                tx.focus_when_shown(key.clone(), true);
                tx.scroll_into_view(key);
            }
            None => tx.focus("search", false),
        }
    }

    /// Keys while the shortcuts are shown. Commands still run.
    pub fn shortcuts_key(&mut self, ev: &KeyEvent) -> bool {
        if !self.keyboard.shortcuts || matches!(ev.key, Key::Command(_) | Key::Function(1)) {
            return false;
        }
        let close = match &ev.key {
            Key::Escape => true,
            Key::Text(t) => t == "?" || t == "q",
            _ => false,
        };
        if close {
            self.keyboard.shortcuts = false;
        }
        true
    }

    /// Keys while a row in the list has the keyboard.
    pub fn list_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(id) = self.list_cursor(tx) else {
            return false;
        };
        if ev.mods.alt || matches!(ev.key, Key::Function(_)) {
            return false;
        }
        if self.shortcuts_key(ev) {
            return true;
        }
        let ids: Vec<&String> = self.listed().map(|d| &d.id).collect();
        let at = ids.iter().position(|i| **i == id).unwrap_or(0);
        let typed = match &ev.key {
            Key::Text(t) => t.as_str(),
            _ => "",
        };
        let to = match (&ev.key, typed) {
            (Key::Down, _) | (_, "j") => (at + 1).min(ids.len() - 1),
            (Key::Up, _) | (_, "k") => at.saturating_sub(1),
            (Key::Home, _) | (_, "g") => 0,
            (Key::End, _) | (_, "G") => ids.len() - 1,
            (Key::Enter, _) | (_, "o") if self.showing_deleted => {
                deleted_options(&id, tx);
                return true;
            }
            (Key::Enter, _) | (_, "o") => {
                self.select_doc(&id, tx);
                tx.blur();
                return true;
            }
            (_, "/") => return self.command("search", tx),
            (Key::Escape, _) if self.showing_deleted && self.search.text.is_empty() => {
                self.showing_deleted = false;
                self.focus_list(tx);
                return true;
            }
            (_, "?") => return self.command("shortcuts", tx),
            (Key::Escape, _) => {
                // Vim's Escape came here from the cells, so it doesn't go back.
                if self.search.text.is_empty() && !self.keyboard.vim.on {
                    tx.blur();
                }
                self.search.clear();
                return true;
            }
            (Key::Tab | Key::Command(_), _) => return false,
            // Nothing meant for the list reaches the cells.
            _ => return true,
        };
        let key = row_key(ids[to]);
        tx.focus(key.clone(), true);
        tx.scroll_into_view(key);
        true
    }

    /// Keys in the field that searches the tables, before it sees them.
    pub fn search_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        match ev.key {
            // Opens the first, and typing goes to its cells even if it was open already.
            Key::Enter => {
                let first = self.listed().next().map(|d| d.id.clone());
                if let Some(id) = first {
                    self.select_doc(&id, tx);
                    tx.blur();
                }
                return true;
            }
            Key::Escape if self.listed().next().is_none() => self.search.clear(),
            Key::Escape | Key::Down => {}
            _ => return false,
        }
        self.focus_list(tx);
        true
    }
}
