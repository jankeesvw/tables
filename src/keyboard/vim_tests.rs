//! Vim mode, repeating, and the commands for whole rows and columns.

use super::*;

/// Three rows with a gap, in vim mode, with A1 selected.
fn vim() -> Window {
    let mut w = Window::blank();
    w.keys("a\tb\t\td\n1\t2\n=A2+1\t4\t5\n");
    w.click_cell("A1");
    w.rt.update(|app, tx| {
        app.command("vim", tx);
    });
    w.frames(1);
    w
}

/// Presses vim's keys, waiting for the clipboard, and tells what is selected.
fn go(w: &mut Window, keys: &str) -> String {
    w.keys(keys);
    w.frames(3);
    w.selected()
}

#[test]
fn vim_keys_move_between_cells() {
    let mut w = vim();
    for (keys, at) in [
        ("l", "B1"),
        ("j", "B2"),
        ("h", "A2"),
        ("k", "A1"),
        ("$", "D1"),
        ("0", "A1"),
        ("3l", "D1"),
        ("G", "D3"),
        ("gg", "D1"),
        ("2G", "D2"),
        ("^", "A2"),
        ("w", "B2"),
        ("w", "A3"),
        ("b", "B2"),
        ("2b", "D1"),
        ("4w", "B3"),
        ("0", "A3"),
        ("{", "A1"),
        ("}", "A3"),
        ("e", "C3"),
        // Ten is a count, not the first column.
        ("10G", "C10"),
        ("gx", "C10"),
        ("gg0", "A1"),
    ] {
        assert_eq!(go(&mut w, keys), at, "{keys}");
    }
    let undo = w.rt.state.doc().undo.len();
    w.cmd('d');
    assert!(w.rt.state.sel().active.row > 3);
    w.cmd('u');
    assert_eq!(w.selected(), "A1");
    // Letters with no meaning type nothing.
    assert_eq!(go(&mut w, "zq%t"), "A1");
    assert!(w.rt.state.editing.is_none());
    assert_eq!(w.rt.state.doc().undo.len(), undo);
}

#[test]
fn vim_opens_a_cell_to_type_and_escape_keeps_it() {
    for (keys, cell, text) in [
        ("\nX", "A1", "aX"),
        ("iX", "A1", "Xa"),
        ("aX", "A1", "aX"),
        ("lAX", "D1", "dX"),
        ("$IX", "A1", "Xa"),
        ("oX", "A2", "1X"),
        ("jOX", "A1", "aX"),
        ("sX", "A1", "X"),
        ("ccX", "A1", "X"),
        ("lCX", "B1", "X"),
    ] {
        let mut w = vim();
        w.keys(keys);
        assert!(w.rt.state.editing.is_some(), "{keys}");
        escape(&mut w);
        assert_eq!(
            (w.input(cell), w.selected().as_str()),
            (text, cell),
            "{keys}"
        );
        assert!(w.rt.state.editing.is_none());
        // Back among the cells, not in the list.
        let at = w.selected();
        assert_ne!(go(&mut w, "j"), at, "{keys}");
    }
    // `O` has nowhere to go from the first row, and `cc` and `C` take the rest of theirs.
    let mut w = vim();
    w.keys("O");
    assert!(w.rt.state.editing.is_none());
    w.keys("lC");
    escape(&mut w);
    assert_eq!((w.input("A1"), w.input("B1"), w.input("D1")), ("a", "", ""));
}

#[test]
fn vim_deletes_copies_and_puts_cells_and_rows() {
    let mut w = vim();
    let row =
        |w: &Window, n: u32| ["A", "B", "C", "D"].map(|c| w.input(&format!("{c}{n}")).to_string());
    let first = row(&w, 1);
    assert_eq!(go(&mut w, "dd"), "A1");
    assert_eq!(row(&w, 1), ["1", "2", "", ""]);
    assert_eq!(row(&w, 2), ["=A1+1", "4", "5", ""]);
    // Rows go in below, moving the rest down, and one `u` takes them out.
    assert_eq!(go(&mut w, "p"), "A2");
    assert_eq!(row(&w, 2), first);
    assert_eq!(w.input("A3"), "=A1+1");
    go(&mut w, "u");
    assert_eq!(w.input("A2"), "=A1+1");
    go(&mut w, "ggP");
    assert_eq!((row(&w, 1), w.selected().as_str()), (first.clone(), "A1"));
    // Counts, motions, and a formula that follows its row.
    go(&mut w, "3Gyyp");
    assert_eq!(w.input("A4"), "=A3+1");
    go(&mut w, "gg2dd");
    assert_eq!(w.input("B1"), "4");
    go(&mut w, "u");
    go(&mut w, "dj");
    assert_eq!(w.input("B1"), "4");
    go(&mut w, "u");
    assert_eq!(row(&w, 1), first);
    w.cmd('r');
    assert_eq!(w.input("B1"), "4");
    go(&mut w, "u");

    // Cells are cleared in place.
    go(&mut w, "gg0dw");
    assert_eq!(row(&w, 1), ["", "b", "", "d"]);
    go(&mut w, "lx");
    assert_eq!(row(&w, 1), ["", "", "", "d"]);
    assert_eq!(go(&mut w, "p"), "B1");
    assert_eq!(row(&w, 1), ["", "b", "", "d"]);
    go(&mut w, "D");
    assert_eq!(row(&w, 1), ["", "", "", ""]);
    go(&mut w, "jd0");
    assert_eq!((w.input("A2"), w.input("B2")), ("", "2"));
    // Escape drops an unfinished one.
    w.keys("2d");
    escape(&mut w);
    assert_eq!(go(&mut w, "j"), "A3");
}

#[test]
fn vim_selects_cells_and_rows() {
    let mut w = vim();
    assert_eq!(go(&mut w, "vlj"), "A1:B2");
    assert_eq!(go(&mut w, "ok"), "A1:B2");
    assert_eq!(go(&mut w, "ol"), "A1:C2");
    escape(&mut w);
    assert_eq!(w.selected(), "C2");
    go(&mut w, "0vly");
    assert_eq!(go(&mut w, "Gjp"), "A4");
    assert_eq!((w.input("A4"), w.input("B4")), ("1", "2"));
    go(&mut w, "ggVjd");
    assert_eq!((w.input("A2"), w.selected().as_str()), ("1", "A1"));
    // A press elsewhere ends it.
    w.keys("v");
    w.click_cell("C2");
    assert_eq!(go(&mut w, "h"), "B2");
    // A dragged selection is one to act on.
    w.drag(w.at("A2"), w.at("B2"));
    go(&mut w, "x");
    assert_eq!((w.input("A2"), w.input("B2")), ("", ""));
}

/// Runs a command by name from the list of them.
fn run(w: &mut Window, name: &str) {
    w.cmd('k');
    w.frames(3);
    w.keys(name);
    w.keys("\n");
    w.frames(3);
}

#[test]
fn a_format_widens_a_column_that_can_no_longer_show_its_numbers() {
    let mut w = Window::blank();
    w.keys("a heading much longer than any number\n2000\t=A2*1000\n30\t7\n");
    w.click_cell("A2");
    w.rt.update(|app, tx| {
        app.change(tx, |s| (0..3).for_each(|col| s.set_width(col, 44.0)));
    });
    let widths = |w: &Window| [0, 1, 2].map(|col| w.rt.state.sheet().width(col));
    let narrow = |w: &Window| {
        crate::keyboard::widths::too_narrow(&w.rt.state)
            .into_keys()
            .collect::<Vec<_>>()
    };
    // B is too narrow from before, and a colour or a format elsewhere is no reason to change it.
    assert_eq!(narrow(&w), [1]);
    w.rt.update(|app, tx| {
        app.command("fill-color:Red", tx);
        app.command("percent", tx);
    });
    assert_eq!(narrow(&w), [1]);
    w.cmd('z');
    assert_eq!(widths(&w), [44.0; 3]);
    run(&mut w, "format column");
    w.keys("currency\n");
    w.frames(3);
    let [a, _, c] = widths(&w);
    // As wide as the numbers need, not the heading.
    assert!(a > 60.0 && a < 120.0, "{a}");
    assert_eq!((w.shown("A2"), c), ("$2,000.00".into(), 44.0));
    assert!(!narrow(&w).contains(&0));
    // The format and the width are one step.
    w.cmd('z');
    assert_eq!((w.shown("A2"), widths(&w)), ("2000".into(), [44.0; 3]));
    // Formatting B itself widens it.
    w.click_cell("B2");
    run(&mut w, "currency");
    assert!(narrow(&w).is_empty());
}

#[test]
fn a_dot_repeats_a_command_where_the_cursor_is() {
    let mut w = vim();
    go(&mut w, "sa much longer piece of text");
    escape(&mut w);
    go(&mut w, "lsanother quite long piece of text");
    escape(&mut w);
    let width = |w: &Window, col| w.rt.state.sheet().width(col);
    let before = width(&w, 1);
    go(&mut w, "h");
    run(&mut w, "fit column");
    assert_eq!(width(&w, 1), before);
    assert_eq!(go(&mut w, "l."), "B1");
    assert!(width(&w, 1) > before);
    // A whole column stays one.
    go(&mut w, "0j");
    run(&mut w, "format column");
    w.keys("currency\n");
    w.frames(3);
    assert_eq!(go(&mut w, "2Gl."), "B2");
    assert_eq!(
        (w.shown("B2"), w.shown("B3")),
        ("$2.00".into(), "$4.00".into())
    );
    // Bold goes on where it is on already, and one undo takes a repeat back.
    let bold = |w: &Window, at| w.rt.state.sheet().style(pos(at)).bold;
    w.cmd('b');
    go(&mut w, "..");
    assert!(bold(&w, "B2"));
    go(&mut w, "j.");
    assert!(bold(&w, "B3"));
    go(&mut w, "u");
    assert!(!bold(&w, "B3") && bold(&w, "B2"));
}

#[test]
fn a_dot_repeats_vims_own_changes() {
    // `~` is Escape.
    for (keys, at, text) in [
        ("sX~j.", "A2", "X"),
        ("iX~j.", "A2", "X1"),
        ("aX~j.", "A2", "1X"),
        ("AX~j0.", "B2", "2X"),
        ("\nX~l.", "B1", "aX"),
        ("x$.", "D1", ""),
        ("dwl.", "B1", ""),
        ("vlcX~j.", "A2", "X"),
        ("vlcX~j.", "B2", ""),
        ("dd.", "B1", "4"),
        ("x2.", "B1", ""),
    ] {
        let mut w = vim();
        for key in keys.chars() {
            if key == '~' {
                w.press(Key::Escape, Mods::NONE);
            } else {
                w.keys(&key.to_string());
            }
            w.frames(2);
        }
        assert_eq!(w.input(at), text, "{keys:?}");
        assert!(w.rt.state.editing.is_none(), "{keys:?}");
    }
    // A formula names the cells beside its new place, and rows go in again.
    let mut w = vim();
    go(&mut w, "4Gs=sum(a2:a3");
    escape(&mut w);
    go(&mut w, "l.");
    assert_eq!(
        (w.input("B4"), w.shown("B4").as_str()),
        ("=SUM(B2:B3)", "6")
    );
    go(&mut w, "ggyyp");
    go(&mut w, ".");
    assert_eq!(
        (w.input("B2"), w.input("B3"), w.input("B4")),
        ("b", "b", "2")
    );
}

#[test]
fn the_last_change_repeats_without_vim_mode_too() {
    let mut w = Window::blank();
    // There is nothing yet.
    run(&mut w, "repeat");
    w.keys("tea\n");
    run(&mut w, "repeat");
    assert_eq!(w.input("A2"), "tea");
    // A dot is still a dot.
    w.keys(".5\n");
    assert_eq!(w.input("A2"), ".5");
    // A colour from the toolbar's popover counts.
    w.click_cell("C1");
    w.click("fill-color");
    w.frames(20);
    w.click("tint-Red");
    w.click_cell("C4");
    run(&mut w, "repeat");
    let red = Some(crate::engine::Tint::Red);
    assert_eq!(w.rt.state.sheet().style(pos("C4")).fill, red);
}

#[test]
fn backspace_clears_in_vim_mode_and_leaves_the_clipboard() {
    let mut w = vim();
    go(&mut w, "yl");
    go(&mut w, "l");
    w.press(Key::Backspace, Mods::NONE);
    assert_eq!((w.input("B1"), w.selected().as_str()), ("", "B1"));
    go(&mut w, "jvh");
    w.press(Key::Backspace, Mods::NONE);
    assert_eq!((w.input("A2"), w.input("B2")), ("", ""));
    assert_eq!(w.selected(), "A2");
    go(&mut w, "p");
    assert_eq!(w.input("A2"), "a");
    go(&mut w, "u");
    go(&mut w, "u");
    assert_eq!((w.input("A2"), w.input("B2")), ("1", "2"));
}

#[test]
fn vim_mode_is_off_until_chosen_and_then_kept() {
    let dir = std::env::temp_dir().join(format!("tables-vim-{}", std::process::id()));
    let path = dir.join("prefs.json");
    let mut app = App::with(Prefs::at(&path));
    assert!(app.vim_status().is_none());
    app.command("vim", &mut rune::Tx::default());
    assert_eq!(
        App::with(Prefs::at(&path)).vim_status().as_deref(),
        Some("NORMAL")
    );
    app.command("vim", &mut rune::Tx::default());
    assert!(App::with(Prefs::at(&path)).vim_status().is_none());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn escape_in_vim_mode_reaches_the_list_last() {
    let mut w = vim();
    w.keys("yy");
    assert!(w.rt.state.clip.is_some() && !w.rt.state.keyboard.vim.unmarked);
    escape(&mut w);
    assert!(w.rt.state.clip.is_some() && w.rt.state.keyboard.vim.unmarked);
    escape(&mut w);
    // Now in the list, where another stays. Its keys leave the cells alone. The slash and colon
    // work from cells.
    escape(&mut w);
    assert_eq!(go(&mut w, "j"), "A1");
    w.keys("ko");
    w.frames(3);
    w.keys(":");
    w.frames(3);
    assert!(w.rt.state.keyboard.commands.is_some());
    escape(&mut w);
    w.keys("/");
    w.frames(3);
    w.keys("lisbon");
    assert_eq!(titles(&w).0, ["Lisbon in April"]);
}

#[test]
fn commands_take_in_whole_rows_and_columns() {
    let mut w = Window::blank();
    let run = |w: &mut Window, name: &str| {
        w.cmd('k');
        w.frames(3);
        w.keys(name);
        w.keys("\n");
        w.frames(3);
    };
    w.keys("1\ta much longer piece of text\n2\tb\n");
    run(&mut w, "goto");
    escape(&mut w);
    run(&mut w, "b2");
    assert_eq!(w.selected(), "B2");
    run(&mut w, "select row");
    let r = w.rt.state.sel().rect();
    assert_eq!((r.rows(), r.cols()), (1, w.rt.state.sheet().cols()));
    run(&mut w, "a1");
    // Formatting a column asks how, and only that.
    run(&mut w, "format column");
    let shown = w.rt.state.keyboard.commands.as_ref().unwrap();
    assert_eq!(shown.only.as_deref(), Some("Format Column A"));
    assert!(shown.found().iter().all(|e| e.id != "new"));
    w.keys("currency\n");
    w.frames(3);
    assert!(w.rt.state.keyboard.commands.is_none());
    assert_eq!(
        (w.shown("A1"), w.shown("A2")),
        ("$1.00".into(), "$2.00".into())
    );
    // One column, then all that are selected, as one step.
    let width = |w: &Window, col| w.rt.state.sheet().width(col);
    let (a, b) = (width(&w, 0), width(&w, 1));
    run(&mut w, "fit column");
    assert_ne!(width(&w, 0), a);
    assert_eq!(width(&w, 1), b);
    w.cmd('a');
    let undo = w.rt.state.doc().undo.len();
    run(&mut w, "fit columns");
    assert!(width(&w, 1) > b);
    assert_eq!(w.rt.state.doc().undo.len(), undo + 1);
    run(&mut w, "c5");
    run(&mut w, "today");
    assert!(w.shown("C5").contains(", 20"));
    run(&mut w, "lisbon");
    assert_eq!(titles(&w).1, "Lisbon in April");
}

#[test]
fn deleting_to_the_end_past_what_is_filled_takes_nothing() {
    let mut w = vim();
    go(&mut w, "$ld$");
    assert_eq!((w.selected().as_str(), w.input("D1")), ("E1", "d"));
    go(&mut w, "0ld$");
    assert_eq!((w.input("A1"), w.input("B1"), w.input("D1")), ("a", "", ""));
}

#[test]
fn a_put_from_an_empty_clipboard_leaves_the_next_paste_alone() {
    for menu in [false, true] {
        let mut w = vim();
        go(&mut w, "yy");
        let text = w.rt.state.clip.as_ref().unwrap().text.clone();
        w.rt.use_clipboard(&rune::clipboard::memory());
        go(&mut w, "p");
        assert_eq!(w.input("A2"), "1");
        w.rt.update(|_, tx| tx.copy(text));
        w.frames(1);
        go(&mut w, "");
        if menu {
            w.rt.update(|app, tx| {
                app.command("paste", tx);
            });
        } else {
            w.cmd('v');
        }
        w.frames(3);
        // Over the first row, with none added.
        assert_eq!((w.input("A1"), w.input("A2")), ("a", "1"), "{menu}");
        assert_eq!(w.input("A3"), "=A2+1");
    }
}

#[test]
fn a_table_named_like_a_cell_opens_before_the_cell() {
    let mut w = Window::blank();
    w.cmd('l');
    w.keys("Q4\n");
    w.click("new");
    run(&mut w, "q4");
    assert_eq!(titles(&w).1, "Q4");
    run(&mut w, "q5");
    assert_eq!(w.selected(), "Q5");
}
