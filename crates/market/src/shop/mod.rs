// The Lost Ark Shop (F9), apart from the Market: its window, and what a pass reads there (`scan`): Mari's Secret
// Shop (mari.rs), the products of the Crystal and Packages tabs (products.rs; what they hold: details.rs and
// preview.rs) and the currency exchange (exchange.rs). Everything there is for sale: no click goes near Buy.
pub mod details;
pub mod exchange;
mod list;
pub mod mari;
pub mod preview;
pub mod products;

use crate::{
    assets,
    game::{Game, ms},
    glyph,
    ocr::{lines, read_box},
    ui::*,
};
use image::RgbaImage;

// ---- The window

/// Opens the shop from wherever the UI is.
pub fn open(g: &mut Game) -> bool {
    close_market(g);
    // F9 would close a shop already open
    close(g);
    g.key("f9");
    // the shop can take a while to load the first time
    if wait(g, 60.0, |img| looks(img, "shop_title")).is_none() {
        return fail(g, "the shop did not open");
    }
    true
}

fn is_up(img: &RgbaImage) -> bool {
    looks(img, "exchange_title") || looks(img, "shop_title")
}

/// Leave closes the shop from either page; pressed only while one of them is up.
pub fn close(g: &mut Game) {
    if !is_up(&g.shot(None)) {
        return;
    }
    if !act(g, 3, 0.0, 5.0, |g| g.click(1814, 1036), |img| !is_up(img)) {
        g.key("esc");
    }
    ms(1000);
}

// the mouse out of the way: off the panels, and off the bottom bar, whose tooltips reach the tables
fn park(g: &mut Game) {
    g.move_to(1900, 600);
}

fn press(g: &mut Game, x: i32, y: i32) {
    g.click(x, y);
    park(g);
}

// Clicks a tab of the shop until `ok`.
fn tab(g: &mut Game, x: i32, ok: impl Fn(&RgbaImage) -> bool) -> bool {
    act(g, 3, 0.0, 7.0, |g| press(g, x, 40), ok)
}

// ---- Reading

// a rectangle's top and bottom cut to its ink: the recogniser drops letters of text small in its crop
fn tight(img: &RgbaImage, x0: u32, x1: u32, y0: u32, y1: u32) -> (u32, u32) {
    let l = lines(img, x0, x1, y0, y1);
    let a = l.first().map_or(y0, |l| l.0.saturating_sub(2));
    let b = l.last().map_or(y1, |l| l.1 + 3);
    (a, b)
}

// The text of a rectangle, line by line. The recogniser writes no spaces, so names are uploaded without them.
fn text(img: &RgbaImage, x0: u32, x1: u32, y0: u32, y1: u32) -> String {
    lines(img, x0, x1, y0, y1)
        .iter()
        .map(|&(a, b)| read_box(img, x0, x1, a.saturating_sub(2), b + 3))
        .collect()
}

// a number with its thousands separators
fn number(t: &str) -> Option<u32> {
    t.trim().replace([',', '.', ' '], "").parse().ok()
}

// "x1200" by the game's font, from after the "x", its first glyph; Err with what was read
fn count(img: &RgbaImage, x0: u32, x1: u32, y0: u32, y1: u32) -> Result<u64, String> {
    let (y0, y1) = tight(img, x0, x1, y0, y1);
    let (glyphs, _) = glyph::segment(img, x0, x1, y0, y1);
    let from = glyphs.get(1).ok_or("no count")?.x0 - 1;
    let t = glyph::read(img, from, x1, y0, y1);
    number(&t).map(u64::from).ok_or(t)
}

// ---- A pass

/// What a pass read in the shop, each under its section's name in the upload.
#[derive(Default, serde::Serialize)]
pub struct Reads {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mari: Option<mari::Mari>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shop: Option<products::Products>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exchange: Option<exchange::Exchange>,
}

impl Reads {
    pub fn count(&self) -> usize {
        self.mari.is_some() as usize
            + self.shop.is_some() as usize
            + self.exchange.is_some() as usize
    }

    /// For the pass's report. Mari's shop and the products are not read by every pass: named only when read, or
    /// still to be.
    pub fn summary(&self, only: &str, mari_read: bool) -> String {
        let read = |r: bool| if r { "read" } else { "not read" };
        let mut text = format!("exchange {}", read(self.exchange.is_some()));
        if self.mari.is_some() || only.contains("mari") && !mari_read {
            text += &format!(", Mari's shop {}", read(self.mari.is_some()));
        }
        if self.shop.is_some() || only.contains("shop") && products_due() {
            text += &format!(", products {}", read(self.shop.is_some()));
        }
        text
    }
}

/// The shop's sections of `only` (mari, shop, exchange) into `out`, one by one, so a stopped pass keeps what was
/// read. Mari's shop and the products are the same in every region: `mari_read` says the round has Mari's already,
/// and the products are read once a week.
pub fn scan(g: &mut Game, only: &str, mari_read: &mut bool, out: &mut Reads) {
    if only.contains("mari") && !*mari_read {
        out.mari = mari::scan(g);
        *mari_read = out.mari.is_some();
        log(&format!("Mari's shop: {:?}", out.mari));
    }
    if only.contains("shop") && products_due() {
        out.shop = products::scan(g);
        let n = out.shop.as_ref().map(|s| s.products.len());
        log(&format!("shop products: {n:?}"));
        if out.shop.is_some() && !quick() {
            let now = chrono::Utc::now().timestamp().to_string();
            std::fs::write(products_read_file(), now).unwrap();
        }
    }
    if only.contains("exchange") {
        out.exchange = exchange::scan(g);
        log(&format!("currency exchange: {:?}", out.exchange));
    }
}

// holds when the products were last read; deleting it reads them on the next pass
fn products_read_file() -> std::path::PathBuf {
    assets::data().join("shop_read")
}

// The products change with the weekly maintenance, which is over by Wednesday 12:00 UTC (1970-01-07 was a
// Wednesday).
fn week(t: i64) -> i64 {
    (t - (6 * 86400 + 12 * 3600)).div_euclid(7 * 86400)
}

fn products_due() -> bool {
    let last: Option<i64> = std::fs::read_to_string(products_read_file())
        .ok()
        .and_then(|s| s.trim().parse().ok());
    let now = chrono::Utc::now().timestamp();
    quick() || last.is_none_or(|t| week(t) < week(now))
}
