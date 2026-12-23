//! Printing a table, and handing it to the other programs on this computer.
//!
//! Linux has no share sheet to ask, so this looks for each way of sending there is: Blip,
//! LocalSend, the machines on the tailnet, and the apps that say they open CSV files.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};

use rune::AppHandle;

use crate::app::App;
use crate::engine::{HAlign, Pos, Value};
use crate::theme::theme;

const BLIP: &str = ".config/omarchy/plugins/nixfred.blip";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// `blip`, `localsend`, `tailnet:<machine>`, or `app:<its desktop file>`.
    pub id: String,
    pub title: String,
}

#[derive(Default)]
pub struct Send {
    pub targets: Vec<Target>,
    worker: Option<Sender<()>>,
}

impl Send {
    /// Looks again at what is installed, for the next time it is shown.
    pub fn look(&self) {
        if let Some(worker) = &self.worker {
            worker.send(()).ok();
        }
    }
}

/// Starts the thread that looks, as asking Tailscale can take a while.
pub fn start(app: AppHandle<App>) {
    let (send, asked) = channel();
    send.send(()).ok();
    app.update(move |app, _| app.keyboard.send.worker = Some(send));
    std::thread::spawn(move || {
        while asked.recv().is_ok() {
            let targets = find();
            app.update(move |app, _| app.keyboard.send.targets = targets);
        }
    });
}

fn find() -> Vec<Target> {
    let target = |id: String, title: String| Target { id, title };
    let mut found = Vec::new();
    let blip = std::env::home_dir().is_some_and(|home| home.join(BLIP).is_dir());
    if blip && has("omarchy-shell") && has("wl-copy") {
        found.push(target("blip".into(), "Send to Blip…".into()));
    }
    if has("localsend") {
        found.push(target("localsend".into(), "Send with LocalSend…".into()));
    }
    if has("omarchy-tailscale-send")
        && let Some(list) = output("tailscale", &["file", "cp", "--targets"])
    {
        for name in machines(&list) {
            let title = format!("Send to {name} with Taildrop");
            found.push(target(format!("tailnet:{name}"), title));
        }
    }
    if let Some(list) = output("gio", &["mime", "text/csv"]) {
        for file in recommended(&list) {
            let entry = (data_dirs().iter())
                .map(|dir| dir.join("applications").join(file))
                .find_map(|path| Some((std::fs::read_to_string(&path).ok()?, path)));
            if let Some((text, path)) = entry
                && let Some(name) = text.lines().find_map(|l| l.strip_prefix("Name="))
            {
                found.push(target(
                    format!("app:{}", path.display()),
                    format!("Open in {name}"),
                ));
            }
        }
    }
    found
}

fn has(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    (out.status.success()).then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The machines `tailscale file cp --targets` lists that are online.
fn machines(list: &str) -> Vec<&str> {
    list.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t').skip(1);
            let name = parts.next().filter(|name| !name.is_empty())?;
            let offline = parts.next().is_some_and(|s| s.starts_with("offline"));
            (!offline).then_some(name)
        })
        .collect()
}

/// The desktop files `gio mime` recommends: apps that open the type itself, not any text.
fn recommended(list: &str) -> Vec<&str> {
    list.lines()
        .skip_while(|line| !line.starts_with("Recommended applications"))
        .skip(1)
        .map_while(|line| line.strip_prefix('\t'))
        .collect()
}

fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".local/share")));
    let shared =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    home.into_iter()
        .chain(std::env::split_paths(&shared))
        .collect()
}

/// Writes a file for another program to read. It is in memory and goes when the session does.
fn hand_over(name: &str, text: &str) -> std::io::Result<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let dir = dir.join("tables");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    std::fs::write(&path, text)?;
    Ok(path)
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for b in path.as_os_str().as_encoded_bytes() {
        match b {
            b'/' | b'-' | b'_' | b'.' | b'~' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' => {
                uri.push(char::from(*b));
            }
            _ => write!(uri, "%{b:02X}").expect("a string takes any text"),
        }
    }
    uri
}

fn notify(title: &str, body: &str) {
    run(vec![vec![
        "notify-send".into(),
        "--app-name=Tables".into(),
        title.into(),
        body.into(),
    ]]);
}

/// Runs commands one after the other, away from the window, and says so when one fails.
fn run(steps: Vec<Vec<String>>) {
    std::thread::spawn(move || {
        for step in steps {
            let done = Command::new(&step[0])
                .args(&step[1..])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if !done.is_ok_and(|s| s.success()) {
                if step[0] != "notify-send" {
                    notify("Couldn’t send the table", &format!("{} failed", step[0]));
                }
                return;
            }
        }
    });
}

/// What to run to give the file at `path` to a target.
fn steps(id: &str, path: &Path) -> Vec<Vec<String>> {
    let file = path.display().to_string();
    let line = |words: &[&str]| words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>();
    match id.split_once(':') {
        Some(("tailnet", machine)) => vec![line(&["omarchy-tailscale-send", machine, &file])],
        Some(("app", entry)) => vec![line(&["gio", "launch", entry, &file])],
        _ if id == "localsend" && has("omarchy-menu-share") => {
            vec![line(&["omarchy-menu-share", "file", &file])]
        }
        _ if id == "localsend" => vec![line(&["localsend", &file])],
        // Blip attaches a copied file when it is pasted, once a conversation is open.
        _ if id == "blip" => vec![
            line(&["wl-copy", "--type", "text/uri-list", &file_uri(path)]),
            line(&["omarchy-shell", "nixfred.blip", "app"]),
            line(&[
                "notify-send",
                "--app-name=Tables",
                "Table copied for Blip",
                "Open a conversation and press Ctrl+V to attach it.",
            ]),
        ],
        _ => Vec::new(),
    }
}

impl App {
    pub fn send_to(&self, id: &str) {
        match hand_over(&file_name(self, "csv"), &self.csv()) {
            Ok(path) => run(steps(id, &path)),
            Err(e) => notify("Couldn’t send the table", &e.to_string()),
        }
    }

    /// Opens the table as a page in the browser, which asks to print it.
    pub fn print(&self) {
        match hand_over(&file_name(self, "html"), &page(self)) {
            Ok(path) => run(vec![vec!["xdg-open".into(), path.display().to_string()]]),
            Err(e) => notify("Couldn’t print the table", &e.to_string()),
        }
    }
}

/// What to call the open table as a file.
fn file_name(app: &App, extension: &str) -> String {
    let title = &app.doc().title;
    let name = if title.is_empty() { "Untitled" } else { title };
    format!("{}.{extension}", name.replace(['/', ':'], "-"))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The table as a page to print. Paper is white, whatever the desktop's theme.
pub fn page(app: &App) -> String {
    crate::omarchy::plainly(|| draw(app))
}

fn draw(app: &App) -> String {
    let (sheet, t) = (app.sheet(), theme(false));
    let (cols, rows) = sheet.used();
    let title = &app.doc().title;
    let title = escape(if title.is_empty() { "Untitled" } else { title });
    let mut out = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{title}</title><style>\
         body{{font:13px system-ui,sans-serif;color:#1d1d1f;print-color-adjust:exact}}\
         h1{{font-size:18px}}table{{border-collapse:collapse}}\
         td{{border:1px solid #d5d5da;padding:4px 8px;height:18px;white-space:pre-wrap}}\
         tr{{break-inside:avoid}}</style><h1>{title}</h1><table><colgroup>"
    );
    for col in 0..cols {
        out += &format!("<col style=\"width:{}px\">", sheet.width(col));
    }
    out += "</colgroup>";
    for row in 0..rows {
        // A heading row is repeated on every page.
        out += match row {
            0 if sheet.header => "<thead>",
            0 => "<tbody>",
            1 if sheet.header => "<tbody>",
            _ => "",
        };
        out += "<tr>";
        for col in 0..cols {
            let p = Pos::new(col, row);
            let style = sheet.style(p);
            let align = style.align.unwrap_or(match app.calc.value(p) {
                Value::Num(_) => HAlign::Right,
                Value::Bool(_) | Value::Err(_) => HAlign::Center,
                _ => HAlign::Left,
            });
            let mut css = String::from(match align {
                HAlign::Left => "text-align:left",
                HAlign::Center => "text-align:center",
                HAlign::Right => "text-align:right",
            });
            if style.bold {
                css += ";font-weight:600";
            }
            if style.italic {
                css += ";font-style:italic";
            }
            if let Some(fill) = style.fill {
                css += &format!(";background:{}", t.fill(fill).hex());
            }
            let ink = style.color.map_or(t.text_on(style.fill), |c| t.ink(c));
            css += &format!(";color:{}", ink.hex());
            let shown = escape(&app.calc.display(sheet, p));
            out += &format!("<td style=\"{css}\">{shown}</td>");
        }
        out += "</tr>";
        if row == 0 && sheet.header {
            out += "</thead>";
        }
    }
    out += "</table><script>addEventListener('load',()=>print())</script>";
    out
}

#[cfg(test)]
mod tests {
    use rune::prefs::Prefs;

    use super::*;
    use crate::engine::Sheet;

    #[test]
    fn only_machines_that_are_on_are_offered() {
        let list = "100.1.1.1\tlaptop\t\n100.1.1.2\tphone\toffline; last seen 2d ago\n100.1.1.3\tdesk\n\nodd";
        assert_eq!(machines(list), ["laptop", "desk"]);
    }

    #[test]
    fn apps_for_any_text_are_left_out() {
        let list = "Default application for “text/csv”: a.desktop\nRegistered applications:\n\ta.desktop\n\tvim.desktop\nRecommended applications:\n\ta.desktop\n\tb.desktop\n";
        assert_eq!(recommended(list), ["a.desktop", "b.desktop"]);
        assert!(recommended("No default applications for “text/csv”\n").is_empty());
    }

    #[test]
    fn a_file_is_named_in_a_way_other_programs_read() {
        let path = Path::new("/run/user/1/tables/Café & co.csv");
        assert_eq!(
            file_uri(path),
            "file:///run/user/1/tables/Caf%C3%A9%20%26%20co.csv"
        );
        assert_eq!(steps("blip", path)[0][3], file_uri(path));
        assert_eq!(
            steps("tailnet:desk", path),
            [[
                "omarchy-tailscale-send",
                "desk",
                "/run/user/1/tables/Café & co.csv"
            ]]
        );
    }

    #[test]
    fn a_printed_page_shows_results_and_no_markup_from_cells() {
        let mut app = App::with(Prefs::memory());
        let mut sheet = Sheet::default();
        for (col, input) in ["<b>&", "=1+1"].into_iter().enumerate() {
            sheet.enter(Pos::new(col as u32, 0), input);
        }
        app.new_doc("A <i>", sheet, &mut rune::Tx::default());
        let page = page(&app);
        assert!(page.contains("<h1>A &lt;i&gt;</h1>"));
        assert!(page.contains(">&lt;b&gt;&amp;</td>"));
        assert!(page.contains("text-align:right;color:#1d1d1fff\">2</td>"));
    }
}
