//! Everything the app can do in one list to search.

use rune::{Key, KeyEvent, PopupEntry, PopupMenu, TextEdit, Tx};

use crate::actions;
use crate::app::App;
use crate::engine::{HAlign, Rect, Tint, parse};
use crate::keyboard::list::row_key;

/// The search field's key.
pub const INPUT: &str = "commands-input";

/// The open list of commands.
pub struct Commands {
    pub query: TextEdit,
    /// The highlighted one of those that match.
    pub pick: usize,
    /// The table the list's cursor was on when this opened from there, which the command is for.
    pub target: Option<String>,
    /// What these are for, when they are only the ones that format the selection.
    pub only: Option<String>,
    all: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub section: &'static str,
    /// Whether it is what the selection or the window has now.
    pub on: bool,
    /// Left out until something is searched for.
    extra: bool,
}

impl Commands {
    /// The commands the search finds, the closest first.
    pub fn found(&self) -> Vec<Entry> {
        let query = self.query.text.trim().to_lowercase();
        if query.is_empty() {
            return self.all.iter().filter(|e| !e.extra).cloned().collect();
        }
        let mut found: Vec<(u8, &Entry)> = (self.all.iter())
            .filter_map(|e| Some((rank(&query, e)?, e)))
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        // Scattered letters are a guess, for when there is nothing better.
        let best = found.first().map_or(0, |(rank, _)| *rank);
        let named = cells(&query).filter(|_| self.only.is_none()).map(|_| {
            let cells = query.to_uppercase();
            Entry {
                id: format!("goto:{cells}"),
                title: format!("Go to {cells}"),
                section: "Cells",
                on: false,
                extra: true,
            }
        });
        let found = (found.into_iter())
            .filter(|(rank, _)| *rank < SCATTERED || *rank == best)
            .map(|(_, e)| e.clone());
        // A table called "Q4" is meant before the cell.
        let (exact, rest): (Vec<_>, Vec<_>) =
            found.partition(|e| named.is_some() && e.title.to_lowercase() == query);
        exact.into_iter().chain(named).chain(rest).collect()
    }
}

/// The cells a search names, such as `b12` or `a:c`.
pub fn cells(text: &str) -> Option<Rect> {
    let formula = format!("={text}");
    match &parse::references(&formula)[..] {
        [(r, span)] if span.len() == text.len() => Some(r.rect()),
        _ => None,
    }
}

/// The rank of a command that only has the search's letters in order, from its first one. One
/// that has them anywhere is a rank further off.
const SCATTERED: u8 = 4;

/// How closely a command matches a search in lower case, 0 being the closest.
fn rank(query: &str, e: &Entry) -> Option<u8> {
    let (title, section) = (e.title.to_lowercase(), e.section.to_lowercase());
    if title.starts_with(query) {
        return Some(0);
    }
    if title.contains(query) {
        return Some(1);
    }
    // "Red" under "Text Color" is as likely to be typed one way round as the other.
    let either = [format!("{title} {section}"), format!("{section} {title}")];
    if query.split_whitespace().all(|w| either[0].contains(w)) {
        return Some(2);
    }
    let letters: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
    let starts = |text: &String| {
        let words: Vec<&str> = text.split_whitespace().collect();
        starts_words(&letters, &words)
    };
    if either.iter().any(starts) {
        return Some(3);
    }
    let scattered = |text: &String| {
        let mut rest = text.chars();
        letters.iter().all(|c| rest.any(|r| r == *c))
    };
    if title.chars().next() == letters.first().copied() && scattered(&title) {
        return Some(SCATTERED);
    }
    either.iter().any(scattered).then_some(SCATTERED + 1)
}

/// Whether the letters are the starts of some of the words, in order: `colred` for "color red".
fn starts_words(letters: &[char], words: &[&str]) -> bool {
    letters.is_empty()
        || (0..words.len()).any(|i| {
            let shared = (words[i].chars().zip(letters))
                .take_while(|(a, b)| a == *b)
                .count();
            (1..=shared).any(|n| starts_words(&letters[n..], &words[i + 1..]))
        })
}

/// The keys that run a command without the list.
pub fn shortcut(id: &str, vim: bool) -> Option<String> {
    let keys = match id {
        "redo" if vim => "R",
        "fill-down" | "fill-right" if vim => return None,
        "shortcuts" => return Some("F1".into()),
        "commands" => "K",
        "search" => "/",
        "rename" => "L",
        "new" => "N",
        #[cfg(not(target_arch = "wasm32"))]
        "import" => "O",
        #[cfg(not(target_arch = "wasm32"))]
        "export" => "Shift+E",
        #[cfg(target_os = "linux")]
        "print" => "P",
        "sidebar" | "show-sidebar" | "hide-sidebar" => "\\",
        "undo" => "Z",
        "redo" => "Shift+Z",
        "cut" => "X",
        "copy" => "C",
        "paste" => "V",
        "bold" => "B",
        "italic" => "I",
        "fill-down" => "D",
        "fill-right" => "R",
        "select-all" => "A",
        "today" => ";",
        _ => return None,
    };
    Some(format!("{HELD}+{keys}"))
}

const HELD: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// The keys a button's tooltip shows.
pub fn tip(id: &str) -> Vec<String> {
    let keys = shortcut(id, false).unwrap_or_default();
    keys.split_terminator('+').map(Into::into).collect()
}

/// Keys and what they do, under a heading.
pub type Shortcuts = (&'static str, Vec<(String, &'static str)>);

/// Every key the app has, in the two columns they are shown in.
pub fn shortcuts(vim: bool) -> [Vec<Shortcuts>; 2] {
    let keys = |list: &[(&str, &'static str)]| -> Vec<(String, &'static str)> {
        list.iter()
            .map(|(k, what)| (k.replace("Ctrl", HELD), *what))
            .collect()
    };
    let list = keys(&[
        ("J / K", "Down and up"),
        ("G / Shift+G", "First and last"),
        ("Enter / O", "Open the table"),
        ("/", "Search"),
        (
            "Esc",
            if vim {
                "Clear the search"
            } else {
                "Clear search, then cells"
            },
        ),
        ("?", "Keyboard shortcuts"),
    ]);
    let cells = keys(&[
        ("Arrows", "Move"),
        ("Shift+Arrows", "Select"),
        ("Ctrl+Arrows", "Jump to the end of the data"),
        ("Page Up / Down", "Move by a page"),
        ("Home", "First column"),
        ("Tab", "Next column"),
        ("Enter / F2", "Edit"),
        ("Delete", "Clear"),
        ("Esc", "Cancel"),
    ]);
    let formulas = keys(&[
        ("Enter / Tab", "Complete the function"),
        ("F2", "Arrows move in the text"),
        ("F4", "Switch between A1 and $A$1"),
    ]);
    let anywhere = [
        ("commands", "All commands"),
        ("shortcuts", "Keyboard shortcuts"),
        ("search", "Search tables"),
        ("rename", "Rename table"),
        ("new", "New table"),
        ("import", "Import CSV"),
        ("export", "Export CSV"),
        ("print", "Print"),
        ("sidebar", "Show or hide the sidebar"),
        ("undo", "Undo"),
        ("redo", "Redo"),
        ("cut", "Cut"),
        ("copy", "Copy"),
        ("paste", "Paste"),
        ("select-all", "Select all"),
        ("today", "Insert today’s date"),
        ("bold", "Bold"),
        ("italic", "Italic"),
        ("fill-down", "Fill down"),
        ("fill-right", "Fill right"),
    ]
    .into_iter()
    .filter_map(|(id, what)| Some((shortcut(id, vim)?, what)))
    .collect();
    if vim {
        let cells = keys(&[
            ("h j k l", "Move"),
            ("0 / $", "First column, last filled"),
            ("^", "First filled in the row"),
            ("gg / G", "First and last row"),
            ("5G", "Row 5"),
            ("w / b", "Next and previous filled"),
            ("e / { / }", "End of the data"),
            ("Ctrl+D / U", "Half a page"),
            ("Enter / a", "Edit at the end"),
            ("i", "Edit at the start"),
            ("I / A", "Edit first or last in row"),
            ("o / O", "Edit the one below, above"),
            ("Esc", "Keep it, then to the list"),
            ("v / V", "Select cells or rows"),
            ("d y c", "Delete, copy, or change to"),
            ("dd yy cc", "The same for the row"),
            ("x / s", "Cut or replace the cell"),
            ("Backspace", "Clear"),
            ("p / P", "Paste, rows below, above"),
            ("u", "Undo"),
            (".", "Repeat the last change"),
            (": / ?", "All commands, shortcuts"),
        ]);
        return [
            vec![("Cells in Vim Mode", cells), ("Formulas", formulas)],
            vec![("Commands", anywhere), ("List of Tables", list)],
        ];
    }
    [
        vec![
            ("List of Tables", list),
            ("Cells", cells),
            ("Formulas", formulas),
        ],
        vec![("Commands", anywhere)],
    ]
}

fn add(all: &mut Vec<Entry>, section: &'static str, items: &[(&str, &str, bool)]) {
    all.extend(items.iter().map(|(id, title, on)| Entry {
        id: (*id).into(),
        title: (*title).into(),
        section,
        on: *on,
        extra: false,
    }));
}

/// Adds what a menu offers, with `lead` before each id, and what its submenus do.
fn add_menu(all: &mut Vec<Entry>, section: &'static str, lead: &str, menu: &PopupMenu) {
    for entry in menu.entries() {
        match entry {
            PopupEntry::Item(item) => all.push(Entry {
                id: format!("{lead}{}", item.id()),
                title: item.title().into(),
                section,
                on: item.is_checked(),
                extra: false,
            }),
            PopupEntry::Submenu { title, menu, .. } => {
                let from = all.len();
                add_menu(all, section, lead, menu);
                for e in &mut all[from..] {
                    e.title = format!("{title} {}", e.title);
                }
            }
            _ => {}
        }
    }
}

fn all(app: &App) -> Vec<Entry> {
    let mut all = Vec::new();
    let r = app.sel().rect();
    let style = app.style();
    let sidebar = if app.sidebar {
        "Hide Sidebar"
    } else {
        "Show Sidebar"
    };
    add(
        &mut all,
        "Tables",
        &[
            ("new", "New Table", false),
            ("search", "Search Tables", false),
            ("list", "Go to List of Tables", false),
            ("sidebar", sidebar, false),
            ("shortcuts", "Keyboard Shortcuts", false),
            ("vim", "Vim Mode", app.keyboard.vim.on),
            ("rename", "Rename Table", false),
            ("header", "Keep First Row in View", app.sheet().header),
            ("duplicate", "Duplicate Table", false),
            ("delete", "Delete Table", false),
        ],
    );
    if !app.deleted.is_empty() {
        let shown = app.showing_deleted;
        add(
            &mut all,
            "Tables",
            &[("deleted", "Recently Deleted", shown)],
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    add(
        &mut all,
        "File",
        &[
            ("import", "Import CSV…", false),
            ("export", "Export CSV…", false),
        ],
    );
    add(
        &mut all,
        "File",
        &[("copy-csv", "Copy Table as CSV", false)],
    );
    #[cfg(target_os = "linux")]
    {
        add(&mut all, "File", &[("print", "Print…", false)]);
        for target in &app.keyboard.send.targets {
            all.push(Entry {
                id: format!("send:{}", target.id),
                title: target.title.clone(),
                section: "Send",
                on: false,
                extra: false,
            });
        }
    }
    add(
        &mut all,
        "Style",
        &[
            ("bold", "Bold", style.bold),
            ("italic", "Italic", style.italic),
            ("text-color", "Text Color…", false),
            ("fill-color", "Fill Color…", false),
            ("left", "Align Left", style.align == Some(HAlign::Left)),
            (
                "center",
                "Align Center",
                style.align == Some(HAlign::Center),
            ),
            ("right", "Align Right", style.align == Some(HAlign::Right)),
        ],
    );
    add_menu(&mut all, "Number Format", "", &actions::format_menu(app));
    add_menu(&mut all, "Insert Total", "", &actions::total_menu());
    add(
        &mut all,
        "Cells",
        &[
            ("undo", "Undo", false),
            ("redo", "Redo", false),
            ("repeat", "Repeat Last Change", false),
        ],
    );
    add_menu(&mut all, "Cells", "", &actions::cell_menu(app));
    if let Some(fit) = all.iter_mut().find(|e| e.id == "fit-cols") {
        // The menu is for the columns under it. Here they need saying.
        let columns = if r.cols() == 1 { "Column" } else { "Columns" };
        fit.title = format!("Fit {columns} to Contents");
    }
    add(
        &mut all,
        "Cells",
        &[
            ("fit-all", "Fit All Columns to Contents", false),
            (
                "format-rows",
                if r.rows() == 1 {
                    "Format Row…"
                } else {
                    "Format Rows…"
                },
                false,
            ),
            (
                "format-cols",
                if r.cols() == 1 {
                    "Format Column…"
                } else {
                    "Format Columns…"
                },
                false,
            ),
            (
                "select-rows",
                if r.rows() == 1 {
                    "Select Row"
                } else {
                    "Select Rows"
                },
                false,
            ),
            (
                "select-cols",
                if r.cols() == 1 {
                    "Select Column"
                } else {
                    "Select Columns"
                },
                false,
            ),
            ("select-all", "Select All", false),
            ("today", "Insert Today’s Date", false),
            ("fill-down", "Fill Down", false),
            ("fill-right", "Fill Right", false),
        ],
    );
    #[cfg(not(target_arch = "wasm32"))]
    add_menu(&mut all, "Keep Tables", "place:", &app.place_menu());
    #[cfg(unix)]
    if !app.connect.agents.is_empty() {
        add(
            &mut all,
            "Agents",
            &[("agents", "Connect Claude or ChatGPT…", false)],
        );
    }
    for (section, id, now) in [
        ("Text Color", "text-color", style.color),
        ("Fill Color", "fill-color", style.fill),
    ] {
        let none = if id == "fill-color" {
            "No Fill"
        } else {
            "Default"
        };
        for tint in std::iter::once(None).chain(Tint::ALL.map(Some)) {
            let name = tint.map(|t| t.name()).unwrap_or_default();
            all.push(Entry {
                id: format!("{id}:{name}"),
                title: if name.is_empty() { none.into() } else { name },
                section,
                on: now == tint,
                extra: true,
            });
        }
    }
    all.extend(app.docs.iter().map(|d| Entry {
        id: format!("open:{}", d.id),
        title: if d.title.is_empty() {
            "Untitled".into()
        } else {
            d.title.clone()
        },
        section: "Open Table",
        on: d.id == app.doc().id,
        extra: true,
    }));
    all
}

impl App {
    /// Opens the list of commands, or closes it again.
    pub fn toggle_commands(&mut self, tx: &mut Tx) {
        if self.keyboard.commands.is_some() {
            return self.close_commands(tx);
        }
        // A deleted table has only its own menu.
        let target = self.list_cursor(tx).filter(|_| !self.showing_deleted);
        self.commit(tx);
        self.rename(tx);
        self.popover = None;
        #[cfg(target_os = "linux")]
        self.keyboard.send.look();
        self.keyboard.commands = Some(Commands {
            query: TextEdit::new(""),
            pick: 0,
            target,
            only: None,
            all: all(self),
        });
        tx.focus_when_shown(INPUT, false);
    }

    /// Opens the commands that format the selection, headed by what it is.
    pub fn format_commands(&mut self, only: String, tx: &mut Tx) {
        let mut all = all(self);
        all.retain(|e| {
            let section = matches!(
                e.section,
                "Style" | "Number Format" | "Text Color" | "Fill Color"
            );
            // The colours themselves are listed.
            (section && !e.title.ends_with('…')) || e.id == "clear-style"
        });
        all.iter_mut().for_each(|e| e.extra = false);
        self.keyboard.commands = Some(Commands {
            query: TextEdit::new(""),
            pick: 0,
            target: None,
            only: Some(only),
            all,
        });
        tx.focus_when_shown(INPUT, false);
    }

    /// Closes the list of commands and gives the keyboard back.
    pub fn close_commands(&mut self, tx: &mut Tx) {
        let Some(commands) = self.keyboard.commands.take() else {
            return;
        };
        match commands.target {
            Some(id) => tx.focus(row_key(&id), true),
            None => tx.blur(),
        }
    }

    pub fn run_command(&mut self, id: &str, tx: &mut Tx) {
        let target = self
            .keyboard
            .commands
            .as_ref()
            .and_then(|c| c.target.clone());
        self.close_commands(tx);
        if let Some(table) = target {
            match id {
                "delete" => {
                    self.delete_doc(&table, tx);
                    return self.focus_list(tx);
                }
                "duplicate" => return self.duplicate_doc(&table, tx),
                "new" | "deleted" | "search" | "list" | "sidebar" | "shortcuts" | "vim"
                | "import" | "agents" => {}
                _ if id.starts_with("place:") || id.starts_with("open:") => {}
                // The rest work on the table on screen.
                _ => self.select_doc(&table, tx),
            }
        }
        self.command(id, tx);
        if id == "deleted" {
            self.focus_list(tx);
        }
    }

    /// Keys in the search field over the commands, before it sees them.
    pub fn commands_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(commands) = &mut self.keyboard.commands else {
            return false;
        };
        let found: Vec<String> = commands.found().iter().map(|e| e.id.clone()).collect();
        let (n, pick) = (found.len().max(1), commands.pick);
        let to = match &ev.key {
            Key::Escape => {
                self.close_commands(tx);
                return true;
            }
            Key::Enter => {
                if let Some(id) = found.get(pick) {
                    self.run_command(id, tx);
                }
                return true;
            }
            Key::Tab if ev.mods.shift => (pick + n - 1) % n,
            Key::Up | Key::Command('p') => (pick + n - 1) % n,
            Key::Down | Key::Tab | Key::Command('n') => (pick + 1) % n,
            _ => {
                commands.pick = 0;
                return false;
            }
        };
        commands.pick = to;
        if let Some(id) = found.get(to) {
            tx.scroll_into_view(format!("command-{id}"));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use rune::prefs::Prefs;

    use super::*;

    #[test]
    fn a_search_needs_no_spaces_and_puts_the_closest_first() {
        let app = App::with(Prefs::memory());
        let found = |query: &str| -> Vec<String> {
            let commands = Commands {
                query: TextEdit::new(query),
                pick: 0,
                target: None,
                only: None,
                all: all(&app),
            };
            commands.found().iter().map(|e| e.id.clone()).collect()
        };
        let reds = ["text-color:Red", "fill-color:Red"];
        for query in ["col red", "colred", "redcol", "ColRed"] {
            assert_eq!(found(query), reds, "{query}");
        }
        assert_eq!(found("fillred"), ["fill-color:Red"]);
        assert_eq!(found("sortasc"), ["sort-up"]);
        assert_eq!(found("alright"), ["right"]);
        assert_eq!(found("bld"), ["bold"]);
        // A plain search has no guesses after it.
        assert_eq!(found("bold"), ["bold"]);
        assert_eq!(found("red")[0], "redo");
        assert!(found("zzz").is_empty());
        assert_eq!(found("b12"), ["goto:B12"]);
        assert_eq!(found("a:c")[0], "goto:A:C");
        assert!(!found("bold b2").iter().any(|id| id.starts_with("goto")));
    }
}
