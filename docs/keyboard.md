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
| `Esc` | Clear the search, then go back to the cells, except in vim mode |
| `Ctrl-K` | Commands for the table under the cursor |
| `?` | All keyboard shortcuts |

## Vim Mode

Turn on Vim Mode from Ctrl-K or the ⋯ menu to use vim's keys in the cells too. A cell is a character to them, and a row is a line: `h` `j` `k` `l`, `0` `$` `gg` `G`, `w` `b`, counts, `v` and `V`, `d` `y` `c` with a motion, `p` and `u`. Typing waits until a cell is opened with Enter, `i`, `a`, `I`, `A`, `o` or `O`, and Escape keeps what was typed. Once there is nothing left to cancel, Escape goes to the list of tables.

`.` repeats the last change where the cursor is now, commands from Ctrl-K included. Without vim mode, Ctrl-K has it as Repeat Last Change. Ctrl-D, Ctrl-U and Ctrl-R do what they do in vim. Press `?` for the whole list.

## In the Code

This lives in `src/keyboard/`. The rest of the app only asks it about each key and command before handling them itself.
