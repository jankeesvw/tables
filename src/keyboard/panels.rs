//! What the keyboard opens over the window: the commands and the shortcuts.

use rune::{Align, El, ScrollSpec, Tx, col, el, icon, row, text, text_input};

use super::commands::{self, Commands};
use crate::app::App;
use crate::theme::{Theme, font, icons};
use crate::ui::panel;

/// Where a panel opens.
const PANEL_Y: f32 = 64.0;
const FIELD_H: f32 = 42.0;

/// Whichever is open, in a window this tall.
pub fn view(app: &App, t: &Theme, height: f32) -> Vec<El> {
    // How tall a panel can be.
    let room = height - PANEL_Y - 16.0;
    if let Some(c) = &app.keyboard.commands {
        return command_list(app, t, c, room).into();
    }
    if !app.keyboard.shortcuts {
        return Vec::new();
    }
    let scrim = el()
        .key("shortcuts-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut App| s.keyboard.shortcuts = false);
    vec![scrim, shortcuts(app, t, room)]
}

/// Vim's mode and the keys waiting for more, for the end of the formula bar.
pub fn vim_status(app: &App, t: &Theme) -> Option<El> {
    Some(
        text(app.vim_status()?)
            .key("vim")
            .role("status")
            .font(font(11.0, 600.0))
            .color(t.muted)
            .pr(14.0),
    )
}

/// The keys there are, by where they work.
fn shortcuts(app: &App, t: &Theme, room: f32) -> El {
    let columns = commands::shortcuts(app.keyboard.vim.on).map(|sections| {
        let mut column = col().grow(1.0).flex_basis(0.0).min_w(0.0);
        for (i, (heading, keys)) in sections.into_iter().enumerate() {
            column = column.child(
                text(heading)
                    .font(font(12.0, 600.0))
                    .color(t.muted)
                    .pt(if i == 0 { 0.0 } else { 14.0 })
                    .pb(4.0),
            );
            column = column.children(keys.into_iter().map(|(keys, what)| {
                row()
                    .w_full()
                    .h(23.0)
                    .gap(10.0)
                    .items_center()
                    .child(
                        text(keys)
                            .font(font(12.0, 600.0))
                            .color(t.text)
                            .w(116.0)
                            .min_w(116.0),
                    )
                    .child(
                        text(what)
                            .font(font(12.0, 400.0))
                            .color(t.text)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
            }));
        }
        column
    });
    row()
        .absolute(0.0, PANEL_Y)
        .w_full()
        .justify_center()
        .child(
            panel(t)
                .key("shortcuts")
                .role("dialog")
                .label("Keyboard Shortcuts")
                .w(700.0)
                .child(
                    col()
                        .key("shortcuts-list")
                        .w_full()
                        .max_h(room)
                        .padding(18.0)
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(row().w_full().gap(24.0).children(columns)),
                ),
        )
}

/// Everything there is to do, under a field to search it.
fn command_list(app: &App, t: &Theme, c: &Commands, room: f32) -> [El; 2] {
    let table = (c.target.as_ref())
        .and_then(|id| app.docs.iter().find(|d| d.id == *id))
        .unwrap_or(app.doc());
    let name = match table.title.as_str() {
        "" => "Untitled",
        title => title,
    };
    let prompt = (c.only.clone()).unwrap_or_else(|| format!("What to do with {name}"));
    let found = c.found();
    let searching = !c.query.text.trim().is_empty();
    let mut rows = Vec::new();
    let mut section = "";
    for (i, e) in found.iter().enumerate() {
        if !searching && e.section != section {
            section = e.section;
            rows.push(
                text(section)
                    .font(font(11.0, 600.0))
                    .color(t.muted)
                    .px(10.0)
                    .pt(if i == 0 { 4.0 } else { 12.0 })
                    .pb(4.0),
            );
        }
        let on = i == c.pick;
        let (ink, sub) = if on {
            (t.on_accent, t.on_accent.alpha(0.8))
        } else {
            (t.text, t.muted)
        };
        let id = e.id.clone();
        let mut line = row()
            .key(format!("command-{}", e.id))
            .role("option")
            .label(e.title.clone())
            .w_full()
            .h(28.0)
            .px(10.0)
            .gap(12.0)
            .items_center()
            .radius(6.0)
            .child(
                text(e.title.clone())
                    .font(font(13.0, 400.0))
                    .color(ink)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .on_press(move |s: &mut App, tx: &mut Tx| s.run_command(&id, tx));
        if searching {
            line = line.child(text(e.section).font(font(12.0, 400.0)).color(sub));
        }
        if let Some(keys) = commands::shortcut(&e.id, app.keyboard.vim.on) {
            line = line.child(text(keys).font(font(12.0, 400.0)).color(sub));
        }
        if e.on {
            line = line.child(icon(&icons::CHECK, 14.0).color(ink));
        }
        rows.push(if on {
            line.fill(t.accent)
        } else {
            line.hover(t.hover)
        });
    }
    if rows.is_empty() {
        rows.push(
            text("No matches")
                .font(font(13.0, 400.0))
                .color(t.muted)
                .align(Align::Center)
                .w_full()
                .py(12.0),
        );
    }
    let field = row()
        .w_full()
        .h(FIELD_H)
        .px(14.0)
        .gap(8.0)
        .items_center()
        .child(icon(&icons::SEARCH, 15.0).color(t.muted))
        .child(
            text_input(&c.query, font(14.0, 400.0))
                .key(commands::INPUT)
                .label("Search commands")
                .placeholder(prompt, t.muted)
                .single_line()
                .color(t.text)
                .caret(t.accent, t.accent.alpha(0.25))
                .align_y(Align::Center)
                .no_focus_ring()
                .grow(1.0)
                .h_full()
                .on_edit(|s: &mut App| {
                    &mut s
                        .keyboard
                        .commands
                        .as_mut()
                        .expect("shown only while open")
                        .query
                })
                .on_input_key(App::commands_key),
        );
    let list = col()
        .key("commands-list")
        .role("listbox")
        .label("Commands")
        .w_full()
        .max_h((room - FIELD_H).min(400.0))
        .padding(6.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .children(rows);
    [
        el().key("commands-scrim")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(|s: &mut App, tx: &mut Tx| s.close_commands(tx)),
        row()
            .absolute(0.0, PANEL_Y)
            .w_full()
            .justify_center()
            .child(
                panel(t)
                    .key("commands")
                    .role("dialog")
                    .label("Commands")
                    .w(520.0)
                    .instant_changes()
                    .child(
                        col()
                            .w_full()
                            .child(field)
                            .child(el().w_full().h(1.0).fill(t.edge))
                            .child(list),
                    ),
            ),
    ]
}
