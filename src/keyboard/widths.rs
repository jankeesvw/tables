//! Columns as wide as what is in them.

use std::collections::BTreeMap;

use rune::Tx;

use crate::app::App;
use crate::engine::{Rect, Value};
use crate::grid::{PAD, fitted_width, squeeze};
use crate::theme::text_width;

/// The columns with numbers they are too narrow to show, and how wide each has to be.
pub fn too_narrow(app: &App) -> BTreeMap<u32, f32> {
    let sheet = app.sheet();
    let mut cols = BTreeMap::new();
    for (p, c) in app.calc.values() {
        let Value::Num(n) = c.value else { continue };
        let style = sheet.style(*p);
        let need = text_width(&app.calc.display(sheet, *p), style.bold);
        let room = sheet.width(p.col) - 2.0 * PAD;
        if need > room && squeeze(n, c.format, style.decimals, room, style.bold) == "###" {
            let widest: &mut f32 = cols.entry(p.col).or_default();
            *widest = widest.max(need + 2.0 * PAD + 4.0);
        }
    }
    cols
}

impl App {
    /// Changes the selection in a way that can make numbers longer, and widens the columns that no
    /// longer show them. Ones that were too narrow already and aren't part of this stay as they
    /// are.
    pub fn widening<T>(&mut self, tx: &mut Tx, f: impl FnOnce(&mut Self, &mut Tx) -> T) -> T {
        let r = self.sel().rect();
        let before = too_narrow(self);
        self.as_one(tx, |s, tx| {
            let done = f(s, tx);
            let mut widths = too_narrow(s);
            widths.retain(|col, _| {
                (r.min.col..=r.max.col).contains(col) || !before.contains_key(col)
            });
            s.change(tx, |sheet| {
                for (col, w) in widths {
                    sheet.set_width(col, w);
                }
            });
            done
        })
    }

    /// Makes the columns of a selection as wide as what is in them.
    pub fn fit(&mut self, r: Rect, tx: &mut Tx) {
        let r = self.sheet().trim(r);
        let widths: Vec<(u32, f32)> = (r.min.col..=r.max.col)
            .map(|col| (col, fitted_width(self, col)))
            .collect();
        self.change(tx, |s| {
            for (col, w) in widths {
                s.set_width(col, w);
            }
        });
    }
}
