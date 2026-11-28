// The products of the Crystal and Packages tabs: their tiles, and what each holds off its View Details window
// (details.rs). Pressed here: the tabs, the page arrows and Leave.
use super::{close, details, number, open, press, tab, text};
use crate::{
    game::{Game, ms},
    glyph,
    ocr::{lines, read_box},
    ui::*,
};
use image::{RgbaImage, imageops};
use std::collections::HashSet;

/// What a product holds: an item (or "Crystal", or a chest) and how many, a chest's contents under it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Entry {
    pub name: String,
    pub count: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contents: Vec<Entry>,
    /// a chest of cards, or listing too much to read (cards, skins): its contents left out
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
}

impl Entry {
    pub fn new(name: String, count: u64) -> Entry {
        Entry {
            name,
            count,
            contents: vec![],
            partial: false,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Product {
    pub tab: &'static str,
    pub name: String,
    pub price: u32,
    /// "royal" or "blue" (Crystals)
    pub currency: &'static str,
    /// purchases left and the limit ("[Monthly]" and the like are in the name); none shown, none
    pub left: Option<u32>,
    pub limit: Option<u32>,
    pub contents: Vec<Entry>,
}

#[derive(Debug, serde::Serialize)]
pub struct Products {
    pub at: String,
    pub products: Vec<Product>,
}

// the tabs read: name, x of its button, a crop of its heading
const TABS: [(&str, i32, &str); 2] = [
    ("Crystal", 680, "shop_crystal"),
    ("Packages", 776, "shop_packs"),
];
// the grid, 6 by 3
const TILES: u32 = 18;
const TILE_W: u32 = 219;
const TILE_H: u32 = 254;

/// The products of both tabs, one unit of work; a further try keeps what was read.
pub fn scan(g: &mut Game) -> Option<Products> {
    crate::strips::context("shop products");
    let (mut done, mut plain) = (vec![], HashSet::new());
    unit(g, "shop products", |g| read(g, &mut done, &mut plain))
}

// `plain`: rows' names that turned out not to be chests, not asked again
fn read(g: &mut Game, done: &mut Vec<Product>, plain: &mut HashSet<String>) -> Option<Products> {
    if !open(g) {
        return None;
    }
    for (name, x, heading) in TABS {
        let shown = tab(g, x, |img| looks(img, heading));
        require(g, shown, &format!("the {name} tab did not show"))?;
        read_tab(g, name, done, plain)?;
    }
    close(g);
    Some(Products {
        at: crate::upload::stamp(),
        products: done.clone(),
    })
}

fn read_tab(
    g: &mut Game,
    tab: &'static str,
    done: &mut Vec<Product>,
    plain: &mut HashSet<String>,
) -> Option<()> {
    for page in 1..=10 {
        // the products draw in after the heading
        ms(1500);
        let grid = g.shot(None);
        let mut found = 0;
        for i in 0..if quick() { 3 } else { TILES } {
            let mut p = match tile(&grid, tab, i) {
                Ok(Some(p)) => p,
                Ok(None) => continue,
                Err(e) => {
                    fail(g, &e);
                    return None;
                }
            };
            found += 1;
            let read = |d: &Product| d.tab == tab && d.name == p.name && d.price == p.price;
            if done.iter().any(read) {
                continue;
            }
            p.contents = details::contents(g, tile_at(i), plain)?;
            log(&format!("  {p:?}"));
            done.push(p);
        }
        // every tab holds products: else the screen has changed
        require(g, found > 0, &format!("{tab}: nothing on page {page}"))?;
        if quick() {
            return Some(());
        }
        // "1/2" between the arrows
        let at = read_box(&g.shot(None), 1150, 1236, 960, 986);
        let d: Vec<u32> = at.chars().filter_map(|c| c.to_digit(10)).collect();
        let read = matches!(d[..], [p, n] if p == page && n >= p);
        require(g, read, &format!("{tab}: page indicator reads {at:?}"))?;
        if d[1] == page {
            return Some(());
        }
        press(g, 1262, 972);
    }
    fail(g, &format!("{tab}: too many pages"));
    None
}

/// Top left of the grid's tile `i`.
pub fn tile_at(i: u32) -> (u32, u32) {
    (547 + TILE_W * (i % 6), 200 + TILE_H * (i / 6))
}

/// The product in tile `i`, without its contents; None for an empty tile.
pub fn tile(img: &RgbaImage, tab: &'static str, i: u32) -> Result<Option<Product>, String> {
    let (x, y) = tile_at(i);
    if lines(img, x + 6, x + 198, y + 140, y + 182).is_empty() {
        return Ok(None);
    }
    let name = text(img, x + 6, x + 198, y + 140, y + 182);
    // a discounted price has the old one struck through above it: the lowest line is the price
    let (a, b) = *lines(img, x + 70, x + 148, y + 192, y + 224)
        .last()
        .ok_or(format!("{tab} {name:?}: no price"))?;
    let price = glyph::read(img, x + 70, x + 148, a - 2, b + 3);
    let price = number(&price).ok_or(format!("{tab} {name:?}: price reads {price:?}"))?;
    // the currency's icon right of the price: Blue Crystals are blue, Royal Crystals are not
    let icon = imageops::crop_imm(img, x + 150, y + 197, 22, 22).to_image();
    let (r, b) = icon
        .pixels()
        .fold((0u32, 0u32), |s, p| (s.0 + p[0] as u32, s.1 + p[2] as u32));
    // "3/5" over the art, on products with a limit
    let limit = read_box(img, x + 70, x + 135, y + 7, y + 26);
    let (left, limit) = match limit.split_once('/') {
        Some((a, b)) => (number(a), number(b)),
        None => (None, None),
    };
    Ok(Some(Product {
        tab,
        name,
        price,
        currency: if b > r * 3 / 2 { "blue" } else { "royal" },
        left,
        limit,
        contents: vec![],
    }))
}
