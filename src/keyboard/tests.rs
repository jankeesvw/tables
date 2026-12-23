//! The keyboard as a person uses it, in the window of the tests around this.

use super::*;

#[path = "vim_tests.rs"]
mod vim;

/// Names of the tables in the list, and of the one on screen.
fn titles(w: &Window) -> (Vec<String>, String) {
    let all = w.rt.state.listed().map(|d| d.title.clone()).collect();
    (all, w.rt.state.doc().title.clone())
}

/// The key of what has the keyboard.
fn focused(w: &mut Window) -> Option<String> {
    let mut key = None;
    w.rt.update(|_, tx| key = tx.focused().map(Into::into));
    key
}

fn escape(w: &mut Window) {
    w.press(Key::Escape, Mods::NONE);
    w.frames(3);
}

/// Gives the list the keyboard, on the open table.
fn to_list(w: &mut Window) {
    w.cmd('/');
    w.frames(3);
    escape(w);
}

#[test]
fn the_list_is_walked_and_opened_with_vim_keys() {
    let mut w = Window::open();
    let (all, open) = titles(&w);
    assert_eq!(open, all[0]);
    to_list(&mut w);
    // It stops at either end, and the open table changes only when asked.
    w.keys("kjj");
    assert_eq!(titles(&w).1, all[0]);
    w.keys("o");
    w.frames(3);
    assert_eq!(titles(&w).1, all[2]);
    // The cells have the keyboard again.
    w.press(Key::Down, Mods::NONE);
    assert_eq!(w.selected(), "A2");
    to_list(&mut w);
    w.keys("jjjjjjk\n");
    w.frames(3);
    assert_eq!(titles(&w).1, all[all.len() - 2]);
    // Opening the one already on screen goes back to its cells too.
    to_list(&mut w);
    w.keys("o");
    w.frames(3);
    w.keys("j");
    assert!(w.rt.state.editing.is_some());
    escape(&mut w);
    assert!(w.rt.state.docs.iter().all(|d| d.undo.is_empty()));
}

#[test]
fn keys_that_mean_nothing_to_the_list_leave_the_cells_alone() {
    let mut w = Window::blank();
    w.keys("kept\n");
    w.click_cell("A1");
    to_list(&mut w);
    w.keys("xq5");
    w.press(Key::Delete, Mods::NONE);
    w.press(Key::Backspace, Mods::NONE);
    assert_eq!((w.input("A1"), w.selected().as_str()), ("kept", "A1"));
    assert!(w.rt.state.editing.is_none());
    // A press on a cell takes the keyboard from the list.
    w.click_cell("B2");
    w.keys("j\n");
    assert_eq!(w.input("B2"), "j");
}

#[test]
fn escape_leaves_the_cells_ready_to_type_in() {
    let mut w = Window::blank();
    w.keys("one\n");
    w.click_cell("A1");
    w.cmd('c');
    w.keys("two");
    for _ in 0..4 {
        escape(&mut w);
    }
    assert!(w.rt.state.clip.is_none());
    w.keys("jo\n");
    assert_eq!(w.input("A1"), "jo");
    // The list gives the keyboard back too, once its search is clear.
    w.cmd('/');
    w.frames(3);
    w.keys("jo");
    escape(&mut w);
    escape(&mut w);
    assert!(focused(&mut w).is_some_and(|key| key.starts_with("table-")));
    escape(&mut w);
    w.keys("kept\n");
    assert_eq!(w.input("A2"), "kept");
}

#[test]
fn return_in_the_search_goes_to_the_cells_of_what_it_found() {
    let mut w = Window::blank();
    w.keys("here\n");
    // Even when that is the table already open.
    for _ in 0..2 {
        w.cmd('/');
        w.frames(3);
        w.keys("here\n");
        w.frames(3);
        assert!(focused(&mut w).is_none());
    }
}

#[test]
fn a_slash_in_the_list_searches_and_escape_goes_back_to_what_was_found() {
    let mut w = Window::open();
    to_list(&mut w);
    w.keys("/");
    w.frames(3);
    w.keys("lisbon");
    assert_eq!(titles(&w).0, ["Lisbon in April"]);
    escape(&mut w);
    w.keys("o");
    w.frames(3);
    assert_eq!(titles(&w).1, "Lisbon in April");
    to_list(&mut w);
    escape(&mut w);
    assert!(titles(&w).0.len() > 1, "a second Escape shows them all");
    // In a cell it is only a slash.
    w.keys("o");
    w.frames(3);
    w.keys("/");
    assert_eq!(w.rt.state.input.text, "/");
}

#[test]
fn search_opens_from_anywhere() {
    let mut w = Window::blank();
    // While typing in a cell, with the sidebar away.
    w.cmd('\\');
    w.keys("kept");
    w.cmd('/');
    w.frames(40);
    w.keys("lisbon");
    assert_eq!(w.input("A1"), "kept");
    assert_eq!(titles(&w).0, ["Lisbon in April"]);
    // Again from the field, what was typed is replaced; then from the commands and shortcuts.
    for open in [None, Some(Key::Command('k')), Some(Key::Function(1))] {
        if let Some(key) = open {
            w.press(key, Mods::NONE);
            w.frames(3);
        }
        w.cmd('/');
        w.frames(3);
        w.keys("reading");
        assert_eq!(w.rt.state.search.text, "reading");
        assert!(w.rt.state.keyboard.commands.is_none() && w.rt.state.popover.is_none());
    }
}

#[test]
fn the_name_is_replaced_from_anywhere() {
    let mut w = Window::blank();
    w.keys("kept");
    w.cmd('l');
    w.keys("First\n");
    assert_eq!((w.input("A1"), titles(&w).1.as_str()), ("kept", "First"));
    // The cells have the keyboard after it.
    w.press(Key::Down, Mods::NONE);
    assert_eq!(w.selected(), "A2");
    w.cmd('k');
    w.frames(3);
    w.cmd('l');
    w.frames(3);
    w.keys("Second\n");
    assert_eq!(titles(&w).1, "Second");
    to_list(&mut w);
    w.cmd('l');
    w.keys("Third\n");
    assert_eq!(titles(&w).1, "Third");
}

#[test]
fn any_command_can_be_found_and_run_by_name() {
    let mut w = Window::blank();
    let run = |w: &mut Window, name: &str| {
        w.cmd('k');
        w.frames(3);
        w.keys(name);
        w.keys("\n");
        w.frames(3);
        assert!(w.rt.state.keyboard.commands.is_none());
    };
    // Opened while typing, it keeps the entry.
    w.keys("4");
    run(&mut w, "bold");
    assert_eq!(w.input("A1"), "4");
    assert!(w.rt.state.style().bold);
    run(&mut w, "currency");
    assert_eq!(w.shown("A1"), "$4.00");
    run(&mut w, "fill red");
    assert_eq!(w.rt.state.style().fill, Some(crate::engine::Tint::Red));
    run(&mut w, "no fill");
    assert_eq!(w.rt.state.style().fill, None);
    run(&mut w, "align right");
    assert_eq!(w.rt.state.style().align, Some(crate::engine::HAlign::Right));
    run(&mut w, "row above");
    assert_eq!(w.input("A2"), "4");
    run(&mut w, "rename");
    w.keys("Costs\n");
    assert_eq!(titles(&w).1, "Costs");
    run(&mut w, "search");
    w.keys("costs");
    assert_eq!(titles(&w).0, ["Costs"]);
    // Closed again, it does nothing and the cells have the keyboard.
    escape(&mut w);
    w.keys("o");
    w.frames(3);
    let at = w.selected();
    w.cmd('k');
    w.frames(3);
    w.keys("delete");
    escape(&mut w);
    assert!(w.rt.state.keyboard.commands.is_none());
    assert_eq!((titles(&w).1.as_str(), w.selected()), ("Costs", at));
}

#[test]
fn every_command_listed_is_one_the_app_knows() {
    let mut w = Window::open();
    w.cmd('k');
    let ids: Vec<String> = (w
        .rt
        .state
        .keyboard
        .commands
        .as_ref()
        .unwrap()
        .found()
        .iter())
    .map(|e| e.id.clone())
    .collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    for id in ids {
        // These open other programs' windows.
        if id == "print" || id.starts_with("place:") {
            continue;
        }
        w.rt.update(|app, tx| {
            app.commit(tx);
            assert!(app.command(&id, tx), "{id}");
        });
    }
}

#[test]
fn a_button_with_a_shortcut_shows_it_in_its_tooltip() {
    let w = Window::open();
    let held = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    for (key, says) in [
        ("bold", format!("Bold {held} B")),
        ("italic", format!("Italic {held} I")),
        ("new", format!("New Table {held} N")),
        ("hide-sidebar", format!("Hide Sidebar {held} \\")),
        ("text-color", "Text Color".into()),
    ] {
        let found = w.rt.elements().into_iter();
        let help = found
            .filter(|e| e.key.as_deref() == Some(key))
            .find_map(|e| e.help.clone());
        assert_eq!(help.as_deref(), Some(says.as_str()));
    }
}

#[test]
fn the_shortcuts_open_from_the_list_and_from_anywhere() {
    let mut w = Window::blank();
    let shown = |w: &mut Window| {
        w.frames(3);
        w.rt.find("shortcuts").is_some()
    };
    // In a cell a question mark is text, and F1 keeps it.
    w.keys("?");
    assert!(!shown(&mut w));
    w.press(Key::Function(1), Mods::NONE);
    assert!(shown(&mut w));
    assert_eq!(w.input("A1"), "?");
    // Keys don't reach the cells behind it.
    w.keys("x");
    w.press(Key::Delete, Mods::NONE);
    assert_eq!(w.input("A1"), "?");
    escape(&mut w);
    assert!(!shown(&mut w));
    to_list(&mut w);
    w.keys("?");
    assert!(shown(&mut w));
    w.keys("j?");
    assert!(!shown(&mut w));
    // The list kept the keyboard, and its place.
    let open = w.rt.state.doc().id.clone();
    w.keys("?");
    w.press(Key::Function(1), Mods::NONE);
    assert!(!shown(&mut w));
    w.keys("o");
    w.frames(3);
    assert_eq!(w.rt.state.doc().id, open);
    w.cmd('k');
    w.frames(3);
    w.keys("shortcuts\n");
    assert!(shown(&mut w));
}

#[test]
fn a_command_from_the_list_is_for_the_table_under_its_cursor() {
    let mut w = Window::open();
    let (all, open) = titles(&w);
    to_list(&mut w);
    w.keys("jj");
    w.cmd('k');
    w.frames(3);
    w.keys("delete table\n");
    w.frames(3);
    let (left, now) = titles(&w);
    assert_eq!(now, open);
    assert!(!left.contains(&all[2]) && left.len() == all.len() - 1);
    // The list still has the keyboard, and closing without a choice keeps the cursor's place.
    w.keys("j");
    w.cmd('k');
    w.frames(3);
    escape(&mut w);
    w.keys("o");
    w.frames(3);
    assert_eq!(titles(&w).1, left[1]);
}

#[test]
fn the_keys_work_in_recently_deleted_too() {
    let mut w = Window::open();
    let open = titles(&w).1;
    w.rt.update(|app, tx| {
        app.delete_doc("books", tx);
        app.delete_doc("trip", tx);
    });
    let run = |w: &mut Window, name: &str| {
        w.cmd('k');
        w.frames(3);
        w.keys(name);
        w.keys("\n");
        w.frames(3);
    };
    run(&mut w, "recently deleted");
    assert!(w.rt.state.showing_deleted);
    assert_eq!(focused(&mut w).as_deref(), Some("table-trip"));
    w.keys("j");
    assert_eq!(focused(&mut w).as_deref(), Some("table-books"));
    // Commands are for the open table, never the deleted one under the cursor.
    w.cmd('k');
    w.frames(3);
    assert!(
        w.rt.state
            .keyboard
            .commands
            .as_ref()
            .unwrap()
            .target
            .is_none()
    );
    escape(&mut w);
    // Opening one offers its menu, and leaves the open table where it was.
    run(&mut w, "go to list");
    assert!(!w.rt.state.showing_deleted);
    run(&mut w, "recently deleted");
    w.keys("o");
    w.frames(3);
    assert!(w.rt.state.menu.is_some());
    assert_eq!(titles(&w).1, open);
    w.rt.update(|app, tx| {
        app.menu = None;
        tx.resolve_popup_menu(None);
    });
    w.frames(3);
    // Escape goes back to the tables, with the keyboard still in the list.
    escape(&mut w);
    assert!(!w.rt.state.showing_deleted);
    let row = format!("table-{}", w.rt.state.doc().id);
    assert_eq!(focused(&mut w).as_deref(), Some(row.as_str()));
}
