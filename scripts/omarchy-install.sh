#!/bin/bash
# Builds Tables and puts it in this user's launcher. `--remove` takes it out; tables are kept.
set -euo pipefail
cd "$(dirname "$0")/.."
prefix=$HOME/.local
files=(
  "$prefix/bin/tables"
  "$prefix/share/applications/app.tables.desktop"
  "$prefix/share/icons/hicolor/1024x1024/apps/app.tables.png"
)

if [ "${1:-}" = --remove ]; then
  rm -f "${files[@]}"
  exit
fi

cargo build --release --locked
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/tables" "${files[0]}"
install -Dm644 /dev/stdin "${files[1]}" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Tables
Comment=A minimal spreadsheet
Comment[nl]=Een eenvoudige spreadsheet
Exec=${files[0]} %U
Icon=app.tables
Categories=Office;Spreadsheet;
MimeType=text/csv;text/tab-separated-values;
StartupWMClass=app.tables
DESKTOP
install -Dm644 assets/icon.png "${files[2]}"
echo "Tables is in the launcher."
