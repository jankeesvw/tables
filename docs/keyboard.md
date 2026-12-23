# Keyboard

Everything Tables can do is behind Ctrl-K: type a few letters of a command and press Return. That includes printing, and sending the table as CSV to what is installed: Blip, LocalSend, a machine on your tailnet, or an app that opens CSV files.

| Key | From anywhere |
| --- | --- |
| `Ctrl-K` | Every command |
| `F1` | All keyboard shortcuts |
| `Ctrl-/` | Search the tables |
| `Ctrl-L` | Rename the open table |
| `Ctrl-P` | Print |

## The List of Tables

Escape or the down arrow in the search goes to the list. "Go to List of Tables" in Ctrl-K does too.

| Key | In the list |
| --- | --- |
| `j` / `k` | Down and up |
| `g` / `G` | First and last |
| `Enter` or `o` | Open the table |
| `/` | Search |
| `Esc` | Clear the search, then go back to the cells |
| `Ctrl-K` | Commands for the table under the cursor |
| `?` | All keyboard shortcuts |

## In the Code

This lives in `src/keyboard/`. The rest of the app only asks it about each key and command before handling them itself.
