// Mari's Secret Shop, on the shop's Home tab: six deals a 12 h period, every period Prev. reaches (72 h). Pressed:
// the Home tab, Prev., Next and Leave.
use super::{close, number, open, press, tab, text};
use crate::{
    game::{Game, ms},
    glyph,
    ocr::read_box,
    ui::*,
};
use chrono::{DateTime, SecondsFormat, Utc};
use image::RgbaImage;

#[derive(Debug, serde::Serialize)]
pub struct Deal {
    pub name: String,
    pub quantity: u32,
    /// Blue Crystals
    pub crystals: u32,
}

#[derive(Debug, serde::Serialize)]
pub struct Period {
    /// UTC; a period lasts 12 h
    pub start: String,
    pub deals: Vec<Deal>,
}

#[derive(Debug, serde::Serialize)]
pub struct Mari {
    pub at: String,
    /// oldest first
    pub periods: Vec<Period>,
}

const PERIOD: i64 = 12 * 3600;
const PREV: i32 = 1325;
const NEXT: i32 = 1815;

/// Mari's deals, one unit of work.
pub fn scan(g: &mut Game) -> Option<Mari> {
    crate::strips::context("mari");
    unit(g, "Mari's shop", read)
}

fn read(g: &mut Game) -> Option<Mari> {
    if !open(g) {
        return None;
    }
    let shown = tab(g, 490, |img| looks(img, "mari_rotates"));
    require(g, shown, "Mari's shop did not show")?;
    // the deals draw in after the panel
    ms(1500);
    for _ in 0..12 {
        if looks(&g.shot(None), "mari_next_off") {
            break;
        }
        page(g, NEXT)?;
    }
    let left = countdown(g)?;
    if left < 90 {
        // about to rotate: wait it out and start again from a fresh shop
        log("Mari's shop is about to rotate");
        ms((left + 15) * 1000);
        return None;
    }
    // rotations are on the hour
    let end = (Utc::now().timestamp() + left as i64 + 1800) / 3600 * 3600;
    let mut periods = vec![];
    for k in 1..=12 {
        let deals = steady(g, "Mari's deals", read_deals)?;
        let start = DateTime::from_timestamp(end - k * PERIOD, 0).unwrap();
        periods.push(Period {
            start: start.to_rfc3339_opts(SecondsFormat::Secs, true),
            deals,
        });
        if looks(&g.shot(None), "mari_prev_off") {
            close(g);
            periods.reverse();
            return Some(Mari {
                at: crate::upload::stamp(),
                periods,
            });
        }
        page(g, PREV)?;
    }
    fail(g, "Mari's shop: Prev. never ran out");
    None
}

// Prev. or Next, until the period's header changes
fn page(g: &mut Game, x: i32) -> Option<()> {
    let header = |img: &RgbaImage| grey_crop(img, 1380, 394, 385, 24);
    let before = header(&g.shot(None));
    press(g, x, 404);
    let turned = wait(g, 10.0, |img| header(img) != before).is_some();
    require(g, turned, "Mari's shop did not turn the page")?;
    // the deals come with the header
    ms(800);
    Some(())
}

// Seconds to the next rotation from "HH:MM:SS"; the recogniser drops a colon now and then.
fn countdown(g: &mut Game) -> Option<u64> {
    steady(g, "Mari's countdown", |img| {
        let t = read_box(img, 1450, 1695, 342, 380);
        let d: Vec<u64> = t
            .chars()
            .filter_map(|c| c.to_digit(10))
            .map(u64::from)
            .collect();
        match d[..] {
            [a, b, c, d, e, f] if a * 10 + b < 12 => {
                Ok((a * 10 + b) * 3600 + (c * 10 + d) * 60 + e * 10 + f)
            }
            _ => Err(t),
        }
    })
}

/// The six deals of the period shown, two a row.
pub fn read_deals(img: &RgbaImage) -> Result<Vec<Deal>, String> {
    (0..6)
        .map(|k| {
            let (x, y) = (1283 + 296 * (k % 2), 434 + 182 * (k / 2));
            let name = text(img, x + 6, x + 278, y + 115, y + 162);
            let price = glyph::read(img, x + 180, x + 249, y + 54, y + 79);
            deal(&name, &price).ok_or(format!("deal {k}: {name:?} {price:?}"))
        })
        .collect()
}

// "Lava'sBreath(Bound)[X10]" and its price
fn deal(text: &str, price: &str) -> Option<Deal> {
    let (name, rest) = text.rsplit_once('[')?;
    let (count, _) = rest.split_once(']')?;
    Some(Deal {
        name: Some(name.trim())
            .filter(|n| n.len() > 2)
            .map(str::to_string)?,
        quantity: number(count.trim_start_matches(['x', 'X']))?,
        crystals: number(price)?,
    })
}
