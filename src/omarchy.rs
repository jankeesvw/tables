//! Tables on Omarchy: its theme, its font and its corners.
//!
//! Everything this fork adds to the look is here. Taylor's files only call in, a line or two at a
//! time, so that his changes merge without conflicts.
//!
//! Omarchy writes the theme in use to `colors.toml` and then reloads Hyprland, which says so on
//! its event socket. Listening there covers themes and window corners alike, with nothing to poll.

use std::cell::Cell;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;

use rune::{AppHandle, Color, Cx, El, PopupEntry, PopupItem, PopupMenu, Tx};
use rune_kit::{Kit, PaletteSeed};
use toml_edit::DocumentMut;

use crate::app::{APP_ID, App};
use crate::engine::Tint;
use crate::engine::sheet::SHADES;
use crate::theme::Theme;

const COLORS: &str = ".local/state/omarchy/current/theme/colors.toml";
/// The least contrast text may have with what is behind it.
const READABLE: f32 = 4.5;
/// How much colour each of [`SHADES`] has, against the Light one.
const SHADED: [f32; SHADES.len()] = [0.45, 1.0, 1.65, 2.3];

/// What the desktop looks like.
#[derive(Clone, Copy)]
struct Look {
    theme: Theme,
    /// The fills in each of [`SHADES`] and the ink for each of [`Tint::ALL`].
    tints: [([Color; SHADES.len()], Color); Tint::ALL.len()],
    /// The roundest a corner gets.
    corner: f32,
}

thread_local! {
    /// The look the window is drawn in. Only the window's own thread has one, and off Omarchy none.
    static LOOK: Cell<Option<Look>> = const { Cell::new(None) };
    /// Whether the window is set in the desktop's monospace font.
    static MONOSPACE: Cell<bool> = const { Cell::new(false) };
}

/// The app in the desktop's look. Off Omarchy it is as it is elsewhere.
pub fn build() -> rune::App<App> {
    // One Tables at a time, as on a Mac: a file opened with it while it runs goes to the window
    // that is open, where a second Tables would keep a list of tables of its own.
    if !rune::single_instance(APP_ID) {
        std::process::exit(0);
    }
    let mut spec = crate::spec(|| {
        LOOK.set(look());
        App::launch()
    });
    spec.view = view;
    if look().is_some()
        && let Some(font) = font()
    {
        let font: &'static str = font.leak();
        spec.families = (font, font);
        MONOSPACE.set(true);
    }
    // Its launcher entry has this name too, so the desktop knows the window by it.
    crate::build_spec(spec).app_id(APP_ID)
}

fn view(app: &App, cx: &mut Cx<App>) -> El {
    let mut el = crate::ui::view(app, cx);
    if let Some(look) = LOOK.get() {
        square(&mut el, look.corner);
    }
    el
}

/// Makes no corner rounder than `corner`, except on circles.
fn square(el: &mut El, corner: f32) {
    let size = el.style.size();
    let width = size.width.into_raw();
    let circle =
        size.width == size.height && width.is_length() && el.vis.radius * 2.0 >= width.value();
    if !circle && el.vis.radius > corner {
        el.vis.radius = corner;
    }
    for child in &mut el.children {
        square(child, corner);
    }
}

pub fn theme() -> Option<Theme> {
    LOOK.get().map(|look| look.theme)
}

pub fn fill(tint: Tint) -> Option<Color> {
    themed(tint).map(|(fill, _)| fill)
}

pub fn ink(tint: Tint) -> Option<Color> {
    themed(tint).map(|(_, ink)| ink)
}

/// The desktop's fill and ink for a tint, unless it's a fixed colour.
fn themed(tint: Tint) -> Option<(Color, Color)> {
    let look = LOOK.get().filter(|_| tint.fixed().is_none())?;
    let (color, shade) = tint.place()?;
    let (fills, ink) = look.tints[color as usize];
    Some((fills[shade as usize], ink))
}

/// How wide cell text draws in the desktop's font.
pub fn text_width(s: &str) -> Option<f32> {
    let em = |c: char| if c < '\u{1100}' { 0.6 } else { 1.2 };
    MONOSPACE
        .get()
        .then(|| s.chars().map(em).sum::<f32>() * 13.0)
}

/// Gives menus and scroll bars the desktop's colours and corners.
pub fn dress(kit: &mut Kit) {
    let Some(Look {
        theme: t, corner, ..
    }) = LOOK.get()
    else {
        return;
    };
    *kit = Kit::from_palette(PaletteSeed {
        bg: t.bg,
        fg: t.text,
        accent: t.accent,
    });
    let r = &mut kit.radius;
    for radius in [&mut r.xs, &mut r.sm, &mut r.md, &mut r.lg, &mut r.xl] {
        *radius = radius.min(corner);
    }
}

/// Asks before deleting a table for good, in a menu of the window's own: Omarchy has no program
/// for the native alert that asks elsewhere, and without one the table would go straight away.
pub fn purge_asking(_: &mut App, id: &str, tx: &mut Tx) {
    let menu = PopupMenu::new()
        .item(PopupItem::new("ask", "You cannot undo this").enabled(false))
        .separator()
        .item(PopupItem::new("cancel", "Cancel"))
        .item(PopupItem::new("purge-now", "Delete Permanently").destructive(true));
    let (id, anchor) = (id.to_string(), format!("table-{id}"));
    tx.popup_menu(menu, anchor, move |s: &mut App, picked, tx| match picked {
        Some("purge-now") => s.purge(&id, tx),
        _ => s.swipe.close(),
    });
}

/// Where tables are when they are in no shared folder, which a Mac calls "On My Mac".
pub const HERE: &str = "On My Computer";

/// Names this computer, not a Mac, in the menu of where tables are kept.
pub fn name_here(menu: &mut PopupMenu) {
    for entry in &mut menu.entries {
        if let PopupEntry::Item(item) = entry
            && item.id == "local"
        {
            item.title = HERE.into();
        }
    }
}

/// The desktop's look as it is now, or `None` off Omarchy.
fn look() -> Option<Look> {
    let colors = std::fs::read_to_string(std::env::home_dir()?.join(COLORS)).ok()?;
    let mut look = from_colors(&colors)?;
    if let Some(corner) = hyprland().and_then(|dir| rounding(&dir).ok()) {
        look.corner = corner;
    }
    Some(look)
}

/// The font picked with `omarchy font set`, which fontconfig knows as monospace.
fn font() -> Option<String> {
    let out = Command::new("fc-match")
        .args(["-f", "%{family[0]}", "monospace"])
        .output()
        .ok()?;
    let name = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// Redraws the window whenever the desktop changes.
pub fn follow(app: AppHandle<App>) {
    let Some(dir) = hyprland() else { return };
    std::thread::spawn(move || {
        // It ends when Hyprland does, and the window with it.
        reloads(&dir, || {
            if let Some(look) = look() {
                app.update_if(move |_, _| {
                    LOOK.set(Some(look));
                    true
                });
            }
        })
        .ok();
    });
}

/// Where the running Hyprland keeps its sockets.
fn hyprland() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let instance = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(runtime.join("hypr").join(instance))
}

fn rounding(dir: &Path) -> io::Result<f32> {
    let mut stream = UnixStream::connect(dir.join(".socket.sock"))?;
    stream.write_all(b"j/getoption decoration:rounding")?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    let reply: serde_json::Value = serde_json::from_str(&reply)?;
    let corner = reply["int"].as_f64().ok_or(io::ErrorKind::InvalidData)?;
    Ok(corner as f32)
}

/// Calls `changed` each time Hyprland has read its settings again, until it goes away.
fn reloads(dir: &Path, mut changed: impl FnMut()) -> io::Result<()> {
    let events = UnixStream::connect(dir.join(".socket2.sock"))?;
    for event in BufReader::new(events).split(b'\n') {
        if event?.starts_with(b"configreloaded>>") {
            changed();
        }
    }
    Ok(())
}

/// The colours Tables comes with and its inks for [`Tint::ALL`], whatever it is drawn in now.
fn plain(dark: bool) -> (Theme, [Color; Tint::ALL.len()]) {
    plainly(|| {
        let plain = crate::theme::theme(dark);
        (plain, Tint::ALL.map(|tint| plain.ink(tint)))
    })
}

/// Does something in the colours Tables comes with, such as drawing on paper.
pub fn plainly<T>(f: impl FnOnce() -> T) -> T {
    let worn = LOOK.take();
    let done = f();
    LOOK.set(worn);
    done
}

/// Lays the theme's colours over the ones Tables comes with.
fn from_colors(text: &str) -> Option<Look> {
    let doc: DocumentMut = text.parse().ok()?;
    let get = |name: &str| rune::hex(doc.get(name)?.as_str()?);
    let (bg, fg) = (get("background")?, get("foreground")?);
    let dark = bg.luminance() < fg.luminance();
    let (own, inks) = plain(dark);
    let accent = readable(get("accent")?, &[bg], fg, 3.0);
    let side = get("dark_background").unwrap_or_else(|| blend(bg, fg, 0.04));

    let tints = std::array::from_fn(|i| {
        let (tint, plain) = (Tint::ALL[i], inks[i]);
        let named = match tint {
            Tint::Gray => Some(blend(bg, fg, 0.55)),
            Tint::Red => get("red"),
            Tint::Orange => get("orange"),
            Tint::Yellow => get("yellow"),
            Tint::Green => get("green"),
            Tint::Teal => get("cyan"),
            Tint::Blue => get("blue"),
            Tint::Purple => get("magenta"),
            Tint::Pink => get("bright_magenta"),
            // Fixed colours, which no theme changes, and shades, which are made below.
            Tint::Black | Tint::White | Tint::Tailwind { .. } | Tint::Shade { .. } => None,
        };
        // Some themes paint every name one hue. A cell marked red has to be red, so where the
        // theme's colour is another one Tables keeps its own.
        let color = named
            .filter(|c| tint == Tint::Gray || same_hue(*c, plain))
            .unwrap_or(plain);
        let fills = shades(bg, fg, color, if tint == Tint::Gray { 0.14 } else { 0.24 });
        // The tint itself is its Light shade.
        let fill = fills[tint.place().expect("a palette entry").1 as usize];
        (fills, readable(color, &[bg, fill], fg, READABLE))
    });

    let theme = Theme {
        bg,
        sidebar: side,
        header: blend(bg, side, 0.5),
        text: fg,
        muted: readable(blend(bg, fg, 0.65), &[bg, side], fg, READABLE),
        secondary: fg.alpha(0.75),
        faint: blend(bg, fg, 0.45),
        // See-through, as the lines are drawn over the fills.
        line: fg.alpha(0.11),
        edge: blend(bg, fg, 0.18),
        accent,
        on_accent: if contrast(accent, bg) > contrast(accent, fg) {
            bg
        } else {
            fg
        },
        hover: fg.alpha(0.07),
        press: fg.alpha(0.13),
        field: fg.alpha(0.07),
        panel: if dark {
            get("lighter_background").unwrap_or_else(|| blend(bg, fg, 0.07))
        } else {
            bg
        },
        danger: tints[1].1,
        ..own
    };
    Some(Look {
        theme,
        tints,
        corner: 0.0,
    })
}

/// A fill's [`SHADES`], from `bg` towards `color`, with `light` of the way in the Light one.
/// Deeper ones take more of its colour, but only as much of its lightness as `fg` still reads on.
fn shades(bg: Color, fg: Color, color: Color, light: f32) -> [Color; SHADES.len()] {
    let toward = |k: f32| blend(bg, color, light * k);
    let deep = SHADED[SHADES.len() - 1];
    // The deepest the text reads on, with Medium halfway to it from Light, so that the two stay
    // apart when there's little room.
    let deepest = (0..=16)
        .map(|step| deep - (deep - 1.0) * step as f32 / 16.0)
        .find(|&k| contrast(fg, toward(k)) >= READABLE)
        .unwrap_or(1.0);
    let lightness = [SHADED[0], 1.0, (1.0 + deepest) / 2.0, deepest];
    std::array::from_fn(|s| {
        let [l, ..] = toward(lightness[s]).to_oklab();
        let [_, a, b, _] = toward(SHADED[s]).to_oklab();
        let shade = Color::from_oklab_mapped([l, a, b, 1.0]);
        readable(shade, &[fg], bg, READABLE)
    })
}

/// `t` of the way from `a` to `b` in steps that look even.
fn blend(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (a.to_oklab(), b.to_oklab());
    Color::from_oklab(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t))
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance(), b.luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, brought towards the text's lightness until it has `least` contrast on all of `on`.
fn readable(color: Color, on: &[Color], text: Color, least: f32) -> Color {
    let [from, a, b, _] = color.to_oklab();
    let to = if text.luminance() > on[0].luminance() {
        1.0
    } else {
        0.0
    };
    (0..=16)
        .map(|step| Color::from_oklab_mapped([from + (to - from) * step as f32 / 16.0, a, b, 1.0]))
        .find(|c| on.iter().all(|on| contrast(*c, *on) >= least))
        .unwrap_or(text)
}

/// Whether both have a colour to speak of, and nearly the same one.
fn same_hue(a: Color, b: Color) -> bool {
    let ([_, a1, b1, _], [_, a2, b2, _]) = (a.to_oklab(), b.to_oklab());
    let (c1, c2) = (a1.hypot(b1), a2.hypot(b2));
    // The cosine of the angle between them: within about 35 degrees.
    c1 > 0.04 && c2 > 0.04 && (a1 * a2 + b1 * b2) / (c1 * c2) > 0.82
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;

    use super::*;

    const NIGHT: &str = r##"
mode = "dark"
accent = "#7aa2f7"
background = "#1a1b26"
dark_background = "#13141c"
lighter_background = "#24283b"
foreground = "#a9b1d6"
red = "#f7768e"
orange = "#eb927b"
yellow = "#e0af68"
green = "#9ece6a"
cyan = "#449dab"
blue = "#7aa2f7"
magenta = "#ad8ee6"
bright_magenta = "#bb9af7"
"##;
    /// Black on white with nothing but greys.
    const PAPER: &str = r##"
accent = "#6e6e6e"
background = "#ffffff"
foreground = "#000000"
red = "#2a2a2a"
green = "#3a3a3a"
"##;
    /// Dark, with a green for every name.
    const MATRIX: &str = r##"
accent = "#82fb9c"
background = "#0b0c16"
foreground = "#ddf7ff"
red = "#50f872"
yellow = "#50f7d4"
green = "#4fe88f"
"##;

    /// Draws in a theme from here on, as the window does.
    fn wear(colors: &str) -> Theme {
        LOOK.set(from_colors(colors));
        theme().unwrap()
    }

    #[test]
    fn corners_are_no_rounder_than_the_desktops_but_circles_stay() {
        let mut el = rune::col()
            .radius(8.0)
            .child(rune::el().size(28.0, 28.0).radius(14.0))
            .child(rune::el().size(28.0, 28.0).radius(7.0))
            .child(rune::el().size(14.0, 3.0).radius(1.5));
        square(&mut el, 1.0);
        let inner = el.children.iter().map(|c| c.vis.radius);
        assert_eq!(el.vis.radius, 1.0);
        assert_eq!(inner.collect::<Vec<_>>(), [14.0, 1.0, 1.0]);
    }

    #[test]
    fn a_theme_gives_the_window_its_colours() {
        let t = wear(NIGHT);
        assert!(t.dark);
        assert_eq!(t.bg.hex(), "#1a1b26ff");
        assert_eq!(t.text.hex(), "#a9b1d6ff");
        assert_eq!(t.accent.hex(), "#7aa2f7ff");
        assert_eq!(t.ink(Tint::Green).hex(), "#9ece6aff");
        assert!(!from_colors(PAPER).unwrap().theme.dark);
    }

    #[test]
    fn text_can_be_read_whatever_the_theme() {
        for (name, colors) in [("night", NIGHT), ("paper", PAPER), ("matrix", MATRIX)] {
            let t = wear(colors);
            for tint in Tint::ALL {
                for on in [t.bg, t.fill(tint)] {
                    let got = contrast(t.ink(tint), on);
                    assert!(got > READABLE - 0.1, "{name}: {} is {got}", tint.name());
                }
            }
            for tint in Tint::fills().flatten() {
                let (got, fill) = (contrast(t.text, t.fill(tint)), tint.fill_name());
                assert!(got > READABLE - 0.1, "{name}: on {fill} is {got}");
            }
            assert!(contrast(t.muted, t.bg) > READABLE - 0.1, "{name}: muted");
            assert!(contrast(t.on_accent, t.accent) >= 2.9, "{name}: buttons");
        }
    }

    #[test]
    fn every_shade_of_a_fill_is_the_themes_own() {
        let t = wear(NIGHT);
        let own = |shade| plainly(|| crate::theme::theme(true).fill(shade).hex());
        for color in 0..Tint::ALL.len() as u8 {
            let shades = (0..SHADES.len() as u8).map(|shade| Tint::shaded(color, shade));
            let fills: Vec<String> = shades.clone().map(|s| t.fill(s).hex()).collect();
            let name = Tint::ALL[color as usize].name();
            for (i, fill) in fills.iter().enumerate() {
                assert!(!fills[..i].contains(fill), "{name}: {fills:?}");
            }
            for shade in shades {
                assert_ne!(t.fill(shade).hex(), own(shade), "{}", shade.name());
                assert_eq!(t.ink(shade).hex(), t.ink(Tint::ALL[color as usize]).hex());
            }
        }
    }

    #[test]
    fn red_stays_red_in_a_theme_without_it() {
        for colors in [PAPER, MATRIX] {
            let t = wear(colors);
            let red = t.ink(Tint::Red);
            LOOK.set(None);
            assert!(same_hue(red, crate::theme::theme(t.dark).ink(Tint::Red)));
            let t = wear(colors);
            assert!(!same_hue(t.ink(Tint::Red), t.ink(Tint::Green)));
        }
    }

    #[test]
    fn a_fixed_colour_is_the_same_in_every_theme() {
        let sky = Tint::try_from("Sky 400".to_string()).unwrap();
        for colors in [NIGHT, PAPER, MATRIX] {
            let t = wear(colors);
            assert_eq!(t.fill(sky).hex(), "#00bcffff");
            assert_eq!(t.ink(Tint::White).hex(), "#ffffffff");
        }
    }

    #[test]
    fn a_dark_theme_still_prints_dark_text_on_white() {
        let app = App::with(rune::prefs::Prefs::memory());
        let plain = crate::keyboard::send::page(&app);
        assert!(plain.contains("color:#1d1d1f"));
        let t = wear(NIGHT);
        assert_eq!(crate::keyboard::send::page(&app), plain);
        // The window keeps its theme.
        assert_eq!(theme().unwrap().text, t.text);
    }

    #[test]
    fn tables_kept_here_are_on_this_computer_not_a_mac() {
        let app = App::with(rune::prefs::Prefs::memory());
        assert_eq!(app.place(), HERE);
        let local = (app.place_menu().entries.into_iter()).find_map(|e| match e {
            PopupEntry::Item(item) if item.id == "local" => Some(item),
            _ => None,
        });
        let local = local.unwrap();
        assert!(local.checked);
        assert_eq!(local.title, HERE);
    }

    #[test]
    fn a_broken_theme_is_left_alone() {
        assert!(from_colors("not a theme").is_none());
        assert!(from_colors("background = \"#000000\"").is_none());
        assert!(from_colors("background = \"{{ bg }}\"\nforeground = 3").is_none());
    }

    #[test]
    fn hyprland_tells_its_corners_and_when_it_reloads() {
        let dir = std::env::temp_dir().join(format!("tables-hypr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ask = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let events = UnixListener::bind(dir.join(".socket2.sock")).unwrap();
        let desktop = std::thread::spawn(move || {
            let (mut s, _) = ask.accept().unwrap();
            let mut asked = [0; 31];
            s.read_exact(&mut asked).unwrap();
            assert_eq!(&asked, b"j/getoption decoration:rounding");
            s.write_all(br#"{"option": "decoration:rounding", "int": 8}"#)
                .unwrap();
            drop(s);
            let (mut s, _) = events.accept().unwrap();
            s.write_all(b"workspace>>2\nconfigreloaded>>\nactivewindow>>a,b\nconfigreloaded>>\n")
                .unwrap();
        });
        assert_eq!(rounding(&dir).unwrap(), 8.0);
        let mut times = 0;
        reloads(&dir, || times += 1).unwrap();
        assert_eq!(times, 2);
        desktop.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
