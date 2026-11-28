// A product's View Details window. Pressed: the top of the product's tile (which flips it, then View Details), the
// chests' chevrons and the X; each row with nothing under it is asked for more (preview.rs).
use super::{
    count,
    list::{Cursor, List, lit, pixels},
    park, press, preview,
    products::Entry,
    tight,
};
use crate::{
    game::{Game, ms},
    ocr::read_box,
    ui::*,
};
use image::RgbaImage;
use std::{collections::HashSet, ops::Range};

// the window opens right of the grid's left half or left of its right half: x offsets from the former
const PLACES: [i32; 2] = [0, -656];
// its list: 11 rows of 57 px, the first centred here
const ROWS: u32 = 11;
const ROW_Y: u32 = 250;
const ROW_H: u32 = 57;
// a chest listing more than this is left out
pub(super) const FOLD: usize = 20;

/// A row of the list: how deep it is under chests, and what it names.
#[derive(Debug)]
pub struct Row {
    pub level: usize,
    pub entry: Entry,
}

/// What the product of the tile at `tile` holds, off its View Details, which is closed again.
pub fn contents(g: &mut Game, tile: (u32, u32), plain: &mut HashSet<String>) -> Option<Vec<Entry>> {
    let dx = open(g, tile)?;
    let entries = read(g, dx, plain)?;
    close_window(
        g,
        (1814 + dx, 190),
        |img| window(img).is_none(),
        "View Details",
    )?;
    Some(entries)
}

/// Where the View Details window is, as an offset from its place on the right; None when there is none.
pub fn window(img: &RgbaImage) -> Option<i32> {
    let (x, y) = ref_at("details_title");
    PLACES
        .into_iter()
        .find(|dx| looks_xy(img, "details_title", x + dx, y))
}

// Flips the tile and opens its View Details. Both clicks are on the tile's top, far above the Buy button a flipped
// tile shows, and only with no window over the grid.
fn open(g: &mut Game, tile: (u32, u32)) -> Option<i32> {
    let (x0, y0) = (tile.0 as i32, tile.1 as i32);
    let (x, y) = (x0 + 101, y0 + 32);
    let img = g.shot(None);
    let clear = window(&img).is_none() && looks(&img, "shop_title");
    require(g, clear, "the products' grid is covered")?;
    press(g, x, y);
    let flipped = |img: &RgbaImage| looks_xy(img, "view_details", x0 + 60, y0 + 24);
    let flipped = wait(g, 5.0, flipped).is_some();
    require(g, flipped, "the product did not flip")?;
    // this click is lost now and then
    let opened = act(
        g,
        3,
        0.0,
        8.0,
        |g| press(g, x, y),
        |img| window(img).is_some(),
    );
    require(g, opened, "View Details did not open")?;
    // the list draws in after the title
    ms(800);
    window(&g.shot(None))
}

// Presses a window's X until it is gone.
pub(super) fn close_window(
    g: &mut Game,
    (x, y): (i32, i32),
    gone: impl Fn(&RgbaImage) -> bool,
    what: &str,
) -> Option<()> {
    let closed = act(g, 3, 0.0, 3.0, |g| press(g, x, y), gone);
    require(g, closed, &format!("{what} did not close"))?;
    ms(500);
    Some(())
}

fn list(dx: i32) -> List {
    List {
        name: "View Details",
        wheel: (1500 + dx, 500),
        x: (1205 + dx) as u32..(1795 + dx) as u32,
        y: 224..848,
        bar: (1806 + dx) as u32,
        track: 240..826,
        end: 828,
        rows: ROWS,
    }
}

// the "L" drawn left of a chest's contents, its upright at `x`, with nothing around it: an icon's art can have
// the shape
fn corner(img: &RgbaImage, x: u32, cy: u32) -> bool {
    let dark = |xs: Range<u32>, ys: Range<u32>| pixels(xs, ys).all(|(x, y)| !lit(img, x, y, 80));
    (x - 1..=x + 1).any(|x| {
        (cy - 7..cy + 3).all(|y| lit(img, x, y, 80) && lit(img, x + 1, y, 80))
            && (x..x + 11).all(|x| lit(img, x, cy + 2, 80))
            && dark(x + 4..x + 11, cy - 7..cy)
            && dark(x - 4..x - 1, cy - 7..cy + 3)
            && dark(x..x + 11, cy + 6..cy + 9)
    })
}

/// Row `k` of the window at `dx`; None below the list.
pub fn row(img: &RgbaImage, dx: i32, k: u32) -> Result<Option<Row>, String> {
    let at = |x: u32| (x as i32 + dx) as u32;
    let cy = ROW_Y + ROW_H * k;
    let (y0, y1) = (cy - 14, cy + 15);
    // a level is 47 px of indent
    // shallowest first: a deeper level's place is inside this row's icon
    let level = (1..=3)
        .find(|&l| corner(img, at(1222 + 47 * (l - 1)), cy))
        .unwrap_or(0);
    let x0 = at(1262 + 47 * level);
    // the count is the last run of ink, "x1200" ending left of the chevron
    let ink = |x: u32| (y0..y1).any(|y| lit(img, x, y, 140));
    let Some(end) = (at(1600)..at(1765)).rev().find(|&x| ink(x)) else {
        return match (x0..at(1600)).any(ink) {
            true => Err(format!("row {k}: a name and no count")),
            false => Ok(None),
        };
    };
    let mut start = end;
    while let Some(x) = (start - 10..start).rev().find(|&x| ink(x)) {
        start = x;
    }
    let (a, b) = tight(img, x0, start - 8, y0 - 4, y1 + 4);
    let name = read_box(img, x0, start - 8, a, b);
    match count(img, start - 4, end + 5, y0 - 4, y1 + 4) {
        Ok(n) if name.len() > 2 => Ok(Some(Row {
            level: level as usize,
            entry: Entry::new(name, n),
        })),
        n => Err(format!("row {k}: {name:?} {n:?}")),
    }
}

// The chest holding the last row, when it lists too much.
fn crowded(rows: &[Row]) -> Option<usize> {
    let level = rows.last()?.level;
    let chest = rows.iter().rposition(|r| r.level < level)?;
    let listed = rows[chest + 1..].iter().filter(|r| r.level == level);
    (listed.count() > FOLD).then_some(chest)
}

// Folds the chest at index `p` of `rows`, the last of them on screen row `k`. The screen, and the row on it below
// the folded chest, to go on from.
fn fold(g: &mut Game, dx: i32, rows: &[Row], p: usize, k: u32) -> Option<Cursor> {
    let chest = &rows[p];
    let name = &chest.entry.name;
    // the list index on screen row 0
    let top = rows.len() - 1 - k as usize;
    if p < top {
        list(dx).scroll(g, p as i32 - top as i32);
        ms(500);
    }
    let at = p.saturating_sub(top) as u32;
    let is_it = |img: &RgbaImage, k: u32| {
        let r = row(img, dx, k).ok().flatten();
        r.is_some_and(|r| r.entry.name == *name && r.level == chest.level)
    };
    let img = g.shot(None);
    let there = window(&img) == Some(dx) && is_it(&img, at);
    require(g, there, &format!("View Details: lost {name:?}"))?;
    log(&format!("  folding {name:?}"));
    press(g, 1776 + dx, (ROW_Y + ROW_H * at) as i32);
    ms(1000);
    // folding can move the view: find the chest again, the nearest to where it was
    let img = g.shot(None);
    let mut near: Vec<u32> = (0..ROWS).collect();
    near.sort_by_key(|k| k.abs_diff(at));
    let k = near.into_iter().find(|&k| is_it(&img, k));
    require(
        g,
        k.is_some(),
        &format!("View Details: lost {name:?} once folded"),
    )?;
    Some(Cursor { img, row: k? + 1 })
}

// Everything the open window lists, read down from its top, a chest proving to list too much to read folded; then
// what is in the chests it shows nothing under. `plain`: names that turned out not to be chests.
fn read(g: &mut Game, dx: i32, plain: &mut HashSet<String>) -> Option<Vec<Entry>> {
    let list = list(dx);
    let mut rows: Vec<Row> = vec![];
    let mut inks = vec![];
    let mut at = Cursor {
        img: g.shot(None),
        row: 0,
    };
    while let Some(r) = list.next(g, &mut at, |img, k| row(img, dx, k))? {
        let under = r.level <= rows.last().map_or(0, |l| l.level + 1);
        let name = &r.entry.name;
        require(
            g,
            under,
            &format!("View Details: {name:?} has no chest above"),
        )?;
        rows.push(r);
        inks.push(ink(&at.img, dx, at.row - 1));
        if let Some(p) = crowded(&rows) {
            at = fold(g, dx, &rows, p, at.row - 1)?;
            rows[p].entry.partial = true;
            rows.truncate(p + 1);
            inks.truncate(p + 1);
        }
        require(g, rows.len() <= 300, "View Details: the list does not end")?;
    }
    require(g, !rows.is_empty(), "View Details lists nothing")?;
    list.scroll(g, -(rows.len() as i32) - 10);
    for i in 0..rows.len() {
        let nested = rows.get(i + 1).is_some_and(|n| n.level > rows[i].level);
        let e = &mut rows[i].entry;
        if nested || e.partial || plain.contains(&e.name) {
            continue;
        }
        if preview::is_cards(&e.name) {
            e.partial = true;
            continue;
        }
        let k = show(g, dx, &inks, i)?;
        let y = (ROW_Y + ROW_H * k) as i32;
        if e.name.contains("AchievementChest") {
            e.contents = achievement(g, dx, y)?;
            continue;
        }
        // a cut-off name could be a chest's too
        if !preview::read(g, (1450 + dx, y), e)? && !e.name.ends_with("...") {
            plain.insert(e.name.clone());
        }
    }
    Some(nest(rows))
}

// Rows to entries, each under the chest above it; `read` saw to it that there is one.
fn nest(rows: Vec<Row>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for r in rows {
        let mut list = &mut out;
        for _ in 0..r.level {
            list = &mut list.last_mut().unwrap().contents;
        }
        list.push(r.entry);
    }
    out
}

// Row `k`'s text as its ink, to know it again: a cut-off name does not read the same twice.
fn ink(img: &RgbaImage, dx: i32, k: u32) -> Vec<bool> {
    let cy = ROW_Y + ROW_H * k;
    pixels((1262 + dx) as u32..(1765 + dx) as u32, cy - 14..cy + 15)
        .map(|(x, y)| lit(img, x, y, 140))
        .collect()
}

// a highlight changes under 70 pixels, another row over 200
fn same(a: &[bool], b: &[bool]) -> bool {
    a.iter().zip(b).filter(|(a, b)| a != b).count() < 150
}

// Scrolls row `i` of the list onto the screen; where it is there. Selecting a row can move the list, so its place
// is found each time by the rows shown.
fn show(g: &mut Game, dx: i32, inks: &[Vec<bool>], i: usize) -> Option<u32> {
    let n = inks.len().min(ROWS as usize);
    for _ in 0..2 {
        ms(300);
        let img = g.shot(None);
        let shown: Vec<_> = (0..n as u32).map(|k| ink(&img, dx, k)).collect();
        let matching = |top: usize| {
            let pairs = shown.iter().zip(&inks[top..]);
            pairs.filter(|(a, b)| same(a, b)).count()
        };
        // the list index on screen row 0; one row may be covered
        let top = (0..=inks.len() - n).max_by_key(|&t| matching(t))?;
        if window(&img) != Some(dx) || matching(top) + 1 < n {
            break;
        }
        // the bottom row's menu would reach the buttons: leave it to a list that ends there
        let last_top = inks.len() - n;
        let want = i.saturating_sub(5).min(last_top);
        if i >= top && (i - top < ROWS as usize - 1 || top == want) {
            let k = (i - top) as u32;
            if same(&shown[k as usize], &inks[i]) {
                return Some(k);
            }
            break;
        }
        list(dx).scroll(g, want as i32 - top as i32);
    }
    fail(g, &format!("View Details: lost row {i}"));
    None
}

// An achievement chest has no preview: its tooltip says "Contains a Chest of 2,600 Crystals."
fn achievement(g: &mut Game, dx: i32, y: i32) -> Option<Vec<Entry>> {
    g.move_to(1450 + dx, y);
    ms(1200);
    let img = g.shot(None);
    park(g);
    // the tooltip is beside the window, on the grid's side
    let x0 = if dx == 0 { 892 } else { 1152 };
    let crystals = crate::ocr::lines(&img, x0, x0 + 296, 150, 1000)
        .into_iter()
        .find_map(|(a, b)| {
            let t = read_box(&img, x0, x0 + 296, a - 2, b + 3);
            let (_, rest) = t.split_once("Chestof")?;
            super::number(rest.split_once("Crystal")?.0)
        });
    let named = "an achievement chest's tooltip names no crystals";
    require(g, crystals.is_some(), named)?;
    Some(vec![Entry::new(format!("Chestof{}Crystals", crystals?), 1)])
}
