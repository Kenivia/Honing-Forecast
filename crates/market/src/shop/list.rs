// The scrolling lists of View Details and Chest Preview: a row a wheel notch, read from the top down.
use super::park;
use crate::{
    game::{Game, ms},
    ui::*,
};
use image::RgbaImage;
use std::ops::Range;

pub struct List {
    /// for errors
    pub name: &'static str,
    /// where the wheel is turned
    pub wheel: (i32, i32),
    /// what of the screen the list fills
    pub x: Range<u32>,
    pub y: Range<u32>,
    /// its scrollbar's column, the run its thumb moves in, and where the thumb is at the bottom
    pub bar: u32,
    pub track: Range<u32>,
    pub end: u32,
    /// rows on screen
    pub rows: u32,
}

/// Where the reading of a list is: the screen, and the next row on it.
pub struct Cursor {
    pub img: RgbaImage,
    pub row: u32,
}

pub fn lit(img: &RgbaImage, x: u32, y: u32, over: u8) -> bool {
    let p = img.get_pixel(x, y);
    p[0].max(p[1]).max(p[2]) > over
}

/// The pixels of a rectangle, column by column.
pub fn pixels(x: Range<u32>, y: Range<u32>) -> impl Iterator<Item = (u32, u32)> {
    x.flat_map(move |x| y.clone().map(move |y| (x, y)))
}

impl List {
    /// Whether the list changed: ink in other places (a highlight under the mouse does not count).
    pub fn moved(&self, a: &RgbaImage, b: &RgbaImage) -> bool {
        pixels(self.x.clone(), self.y.clone())
            .filter(|&(x, y)| lit(a, x, y, 140) != lit(b, x, y, 140))
            .count()
            > 150
    }

    // no scrollbar, or its thumb at the bottom
    fn at_bottom(&self, img: &RgbaImage) -> bool {
        let bar = |y: u32| (self.bar..self.bar + 2).any(|x| lit(img, x, y, 60));
        bar(self.end) || !self.track.clone().any(bar)
    }

    /// Down `notches` rows, up when negative.
    pub fn scroll(&self, g: &mut Game, notches: i32) {
        if notches != 0 {
            g.scroll(self.wheel.0, self.wheel.1, notches);
            park(g);
            ms(250);
        }
    }

    // a row down: the screen showing it, None at the end
    fn down(&self, g: &mut Game, before: &RgbaImage) -> Option<Option<RgbaImage>> {
        for _ in 0..3 {
            self.scroll(g, 1);
            if let Some(img) = wait(g, 1.0, |img| self.moved(before, img)) {
                return Some(Some(img));
            }
            if self.at_bottom(before) {
                return Some(None);
            }
        }
        fail(g, &format!("{}: the list did not scroll", self.name));
        None
    }

    /// The next row by `read`, off the screen or a row further down. Some(None) at the list's end; None when it
    /// does not read.
    pub fn next<T>(
        &self,
        g: &mut Game,
        at: &mut Cursor,
        read: impl Fn(&RgbaImage, u32) -> Result<Option<T>, String>,
    ) -> Option<Option<T>> {
        if at.row == self.rows {
            let Some(img) = self.down(g, &at.img)? else {
                return Some(None);
            };
            (at.img, at.row) = (img, self.rows - 1);
        }
        match read(&at.img, at.row) {
            Ok(Some(v)) => {
                at.row += 1;
                Some(Some(v))
            }
            Ok(None) if self.at_bottom(&at.img) => Some(None),
            Ok(None) => {
                fail(g, &format!("{}: a blank row in the list", self.name));
                None
            }
            Err(e) => {
                fail(g, &format!("{}: {e}", self.name));
                None
            }
        }
    }
}
