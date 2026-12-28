## Tables

This is a version of Tables that runs on [Omarchy](https://omarchy.org). It is a fork of [Taylor Otwell's Tables](https://github.com/taylorotwell/tables), originally made for macOS.

Tables is a minimal, native spreadsheet app. It's like Apple Notes for Excel.

- Over 100 of the functions you already know, from `SUM` and `IF` to `XLOOKUP`.
- Currency, percent and date formats, text styles, and cell colors.
- Sorting, filling, and undo.
- Deleted tables stay in Recently Deleted for 30 days, so you can recover them.
- CSV import and export.
- Tables kept on your computer, or in Dropbox or any other folder you choose.
- A built-in MCP server, so you can modify tables from Claude or ChatGPT.

Tables is written in Rust with [Rune](https://github.com/anomalyco/rune).

<p align="center"><img src="assets/screenshot-omarchy.png" width="750" alt="Tables on Omarchy showing a shopping list"></p>

## Installing Tables

You need Rust, which `omarchy install dev-env rust` installs. Then build Tables and add it to the launcher:

```bash
git clone https://github.com/jankeesvw/tables
cd tables
scripts/omarchy-install.sh
```

Run the script again to update, or with `--remove` to uninstall. Your tables are kept.

On a Mac, use [the original](https://github.com/taylorotwell/tables) instead.

## On Omarchy

Tables uses the current theme, the system font and the corners of your windows. An open window changes along when you switch themes, and a new font shows after a restart. Shortcuts use Ctrl instead of Command. Ctrl-K lists every command, and [the keyboard guide](docs/keyboard.md) has the rest. A CSV file you open with Tables from the file manager becomes a table, and opening it again goes back to that table.

## Connecting Your Agents

Tables speaks [MCP](https://modelcontextprotocol.io), so an agent can read, create and edit your tables while you watch. Ctrl-Z takes back an agent's edits one step at a time, and agents can't delete a table.

To add Tables to Claude Code:

```bash
claude mcp add --scope user tables -- ~/.local/bin/tables mcp
```

To add Tables to Codex:

```bash
codex mcp add tables -- ~/.local/bin/tables mcp
```

Then ask for something like "Make a table comparing these three quotes". Tables opens by itself if it is closed.
