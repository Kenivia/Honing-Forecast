// Chest Preview: what a chest holds that View Details shows nothing under. Pressed: the menu's Chest Preview (after
// Ctrl+right-click on a View Details row), the magnifiers, back and the X.
use super::{
    count,
    details::{FOLD, close_window},
    list::{Cursor, List, lit, pixels},
    park, press,
    products::Entry,
    text,
};
use crate::{
    game::{Game, ms},
    ocr::{lines, similar},
    ui::*,
};
use image::RgbaImage;

// the window can be dragged and the game remembers where to: positions here are from its usual place (`window`).
// 10 entries of 50 px, the first's icon centred here
const ROWS: u32 = 10;
const ROW_Y: u32 = 396;
const ROW_H: u32 = 50;
fn list((dx, dy): (i32, i32)) -> List {
    let x = |x: i32| (x + dx) as u32;
    let y = |y: i32| (y + dy) as u32;
    List {
        name: "Chest Preview",
        wheel: (1550 + dx, 600 + dy),
        x: x(1385)..x(1740),
        // its header is included so that another chest counts as a move
        y: y(285)..y(870),
        bar: x(1748),
        track: y(390)..y(848),
        end: y(850),
        rows: ROWS,
    }
}

/// Where the preview is, as an offset from its usual place; None when there is none.
pub fn window(img: &RgbaImage) -> Option<(i32, i32)> {
    find(img, "preview_title")
}

// card packs only list cards: not worth opening
pub(super) fn is_cards(name: &str) -> bool {
    name.contains("CardPack")
}

/// Ctrl+right-clicks the View Details row at (x, y) and puts what its Chest Preview lists into `chest`; false when
/// no menu comes up: not a chest.
pub(super) fn read(g: &mut Game, (x, y): (i32, i32), chest: &mut Entry) -> Option<bool> {
    // the menu opens below the cursor, which stays high enough for it to end above the window's buttons
    let y = y.min(795);
    g.ctrl_right_click(x, y);
    let menu = |img: &RgbaImage| looks_xy(img, "menu_preview", x + 9, y + 53);
    if wait(g, 1.0, menu).is_none() {
        park(g);
        return Some(false);
    }
    press(g, x + 56, y + 62);
    let opened = wait(g, 5.0, |img| window(img).is_some());
    require(g, opened.is_some(), "Chest Preview did not open")?;
    ms(800);
    let at = window(&g.shot(None));
    require(g, at.is_some(), "Chest Preview closed again")?;
    let (dx, dy) = at?;
    read_open(g, (dx, dy), chest, 0)?;
    let gone = |img: &RgbaImage| window(img).is_none();
    close_window(g, (1756 + dx, 257 + dy), gone, "Chest Preview")?;
    Some(true)
}

/// Entry `k` of the preview at `at`, and whether it is a chest (has a magnifier); None below the list.
pub fn row(img: &RgbaImage, at: (i32, i32), k: u32) -> Result<Option<(Entry, bool)>, String> {
    let x = |x: i32| (x + at.0) as u32;
    let (x0, x1) = (x(1432), x(1700));
    let cy = ((ROW_Y + ROW_H * k) as i32 + at.1) as u32;
    if lines(img, x0, x1, cy - 19, cy + 1).is_empty() {
        return Ok(None);
    }
    let name = text(img, x0, x1, cy - 19, cy + 1);
    let chest = pixels(x(1707)..x(1727), cy - 18..cy + 2)
        .filter(|&(x, y)| lit(img, x, y, 90))
        .count()
        > 20;
    match count(img, x0, x(1530), cy + 1, cy + 19) {
        Ok(n) if name.len() > 2 => Ok(Some((Entry::new(name, n), chest))),
        n => Err(format!("entry {k}: {name:?} {n:?}")),
    }
}

// Presses a magnifier or back, until the preview shows another chest.
fn turn(g: &mut Game, at: (i32, i32), x: i32, y: i32) -> Option<()> {
    let before = g.shot(None);
    press(g, x + at.0, y + at.1);
    let turned = wait(g, 5.0, |img| list(at).moved(&before, img)).is_some();
    require(g, turned, "Chest Preview did not change")?;
    ms(800);
    Some(())
}

// The open preview's entries into `chest`, then the chests among them by their magnifiers, and back. A chest
// listing too much is left `partial`.
fn read_open(g: &mut Game, win: (i32, i32), chest: &mut Entry, depth: u32) -> Option<()> {
    let list = list(win);
    let mut out: Vec<(Entry, bool)> = vec![];
    let mut at = Cursor {
        img: g.shot(None),
        row: 0,
    };
    while let Some(e) = list.next(g, &mut at, |img, k| row(img, win, k))? {
        out.push(e);
        if out.len() > FOLD {
            chest.partial = true;
            return Some(());
        }
    }
    require(g, !out.is_empty(), "Chest Preview lists nothing")?;
    let len = out.len();
    for (j, (e, inner)) in out.iter_mut().enumerate() {
        if !*inner {
            continue;
        }
        if is_cards(&e.name) {
            e.partial = true;
            continue;
        }
        // chains of same-named chests go a few deep
        require(g, depth < 6, "Chest Preview: chests too deep")?;
        list.scroll(g, -(len as i32) - 5);
        let top = j.saturating_sub(5).min(len.saturating_sub(ROWS as usize));
        list.scroll(g, top as i32);
        ms(500);
        let k = (j - top) as u32;
        let there = row(&g.shot(None), win, k).ok().flatten();
        let there = there.is_some_and(|(t, _)| similar(&t.name, &e.name) >= 0.9);
        require(g, there, &format!("Chest Preview: lost {:?}", e.name))?;
        turn(g, win, 1717, (ROW_Y + ROW_H * k) as i32 - 8)?;
        read_open(g, win, e, depth + 1)?;
        turn(g, win, 1401, 305)?;
    }
    chest.contents = out.into_iter().map(|(e, _)| e).collect();
    Some(())
}
