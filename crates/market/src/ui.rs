// Getting around the game's windows, in 1080p client pixels, with checks that each step took, and the units of
// work that are tried again from a reset UI when one does not.
use crate::{
    game::{Game, check_abort, ms},
    glyph,
    ocr::{parse_number, read_box, similar},
};
use hf_scanner::{
    image_utils::{
        common::Rect,
        template_matching::{DEFAULT_TEMPLATE_MATCHING_CONFIDENCE, template_match},
    },
    interface::setup::OneIconConfig,
};
use image::RgbaImage;
use std::time::{Duration, Instant};

pub const ROW0: i32 = 333;
pub const ROW_STEP: i32 = 57;

pub fn row_y(i: usize) -> i32 {
    ROW0 + ROW_STEP * i as i32
}

/// The last line logged and when (UTC), for the agent's status.
pub static LAST_LOG: std::sync::Mutex<(String, String)> =
    std::sync::Mutex::new((String::new(), String::new()));

/// Appends to scan.log (assets::data) and prints.
pub fn log(s: &str) {
    use std::io::Write;
    *LAST_LOG.lock().unwrap() = (s.to_string(), crate::upload::stamp());
    let line = format!("{} {s}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    println!("{line}");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(crate::assets::data().join("scan.log"))
        .unwrap();
    writeln!(f, "{line}").unwrap();
}

/// Keeps a screenshot of something that could not be read.
pub fn keep(img: &RgbaImage, what: &str) {
    let dir = crate::assets::data_dir("debug");
    let name = format!(
        "{}_{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        what.replace([' ', '/', ':'], "_")
    );
    img.save(dir.join(&name)).unwrap();
}

/// A number of the game's digit font; Err with the glyphs read when it is not one.
pub fn num(
    img: &RgbaImage,
    x0: u32,
    x1: u32,
    y0: u32,
    y1: u32,
    decimal: bool,
) -> Result<Option<f64>, String> {
    let t = glyph::read(img, x0, x1, y0, y1);
    if t.is_empty() {
        return Err(t);
    }
    parse_number(&t, decimal).ok_or(t)
}

pub fn text_like(
    img: &RgbaImage,
    x0: u32,
    x1: u32,
    y0: u32,
    y1: u32,
    want: &str,
    min: f64,
) -> bool {
    similar(&read_box(img, x0, x1, y0, y1), want) >= min
}

/// Quick test pass: a few rows and searches per path (`market_scan --quick`).
pub static QUICK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn quick() -> bool {
    QUICK.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn market_open(img: &RgbaImage) -> bool {
    looks(img, "market_title")
}

/// Polls the screen until `ok` holds, up to `secs`; the screenshot that showed it.
pub fn wait(g: &mut Game, secs: f64, ok: impl Fn(&RgbaImage) -> bool) -> Option<RgbaImage> {
    let end = Instant::now() + Duration::from_secs_f64(secs);
    loop {
        let img = g.shot(None);
        if ok(&img) {
            return Some(img);
        }
        if Instant::now() >= end {
            return None;
        }
        ms(250);
    }
}

/// Does `f` until the screen shows `ok`: `delay` seconds before each try, then up to `secs` for the screen. Only for actions that are harmless to repeat once they took.
pub fn act(
    g: &mut Game,
    tries: u32,
    delay: f64,
    secs: f64,
    mut f: impl FnMut(&mut Game),
    ok: impl Fn(&RgbaImage) -> bool,
) -> bool {
    (0..tries).any(|_| {
        ms((delay * 1000.0) as u64);
        f(g);
        wait(g, secs, &ok).is_some()
    })
}

/// Closes the Market by its X: Alt+Y would type a "y" into a focused search box.
pub fn close_market(g: &mut Game) {
    if market_open(&g.shot(None))
        && !act(
            g,
            3,
            0.0,
            3.0,
            |g| g.click(1625, 111),
            |img| !market_open(img),
        )
    {
        g.key("esc");
        ms(800);
    }
}

/// Back to the bare game screen, where every unit of work can start: the Market and the shop closed.
// Only the windows the scanner opens are closed. Recovering from a lost connection (the game's reconnect
// prompt, the log-in or server screens) belongs here too and is not handled yet: to be investigated.
pub fn reset(g: &mut Game) {
    close_market(g);
    crate::shop::close(g);
}

/// Ends the round (`Closed`) when the game says the region is closed (maintenance).
pub fn check_closed(img: &RgbaImage) {
    if looks(img, "region_closed") {
        log("the region is closed");
        std::panic::panic_any(crate::game::Closed(img.clone()));
    }
}

/// The screen at the moment a step failed, for `unit` (its own shot is taken after the step's cleanup).
static FAIL: std::sync::Mutex<Option<RgbaImage>> = std::sync::Mutex::new(None);

/// Logs why a step failed and keeps the screen as it is now; false.
pub fn fail(g: &mut Game, why: &str) -> bool {
    log(why);
    *FAIL.lock().unwrap() = Some(g.shot(None));
    false
}

/// `fail` unless `ok`, for the steps of a unit of work.
pub fn require(g: &mut Game, ok: bool, why: &str) -> Option<()> {
    if !ok {
        fail(g, why);
    }
    ok.then_some(())
}

// seconds waited before each further try of a unit of work
const BACKOFF: [u64; 3] = [5, 20, 60];

/// Runs a unit of work (a Market section, a search, the currency exchange); when it fails (None), keeps a
/// screenshot, resets the UI, waits longer each time and runs it again. None once every try failed.
pub fn unit<T>(g: &mut Game, what: &str, mut f: impl FnMut(&mut Game) -> Option<T>) -> Option<T> {
    let mut img = None;
    for k in 0..=BACKOFF.len() {
        FAIL.lock().unwrap().take();
        let v = f(g);
        crate::report::step(g, what, v.is_some());
        if v.is_some() {
            return v;
        }
        // no use trying again offline or without the game: the round ends and the agent recovers
        if !crate::game::running() {
            panic!("{what}: the game is not running");
        }
        let shot = FAIL.lock().unwrap().take().unwrap_or_else(|| g.shot(None));
        keep(&shot, what);
        check_closed(&shot);
        check_closed(&g.shot(None));
        if crate::report::OFFLINE.load(std::sync::atomic::Ordering::Relaxed) {
            panic!("{what}: failed while offline");
        }
        // every failed try goes to R2 and Discord with its reason (the last log line)
        if k < BACKOFF.len() {
            let why = LAST_LOG.lock().unwrap().0.clone();
            let text = format!("{what}: try {}/{} failed ({why})", k + 1, BACKOFF.len() + 1);
            crate::report::event("error", &text, Some(&shot));
        }
        img = Some(shot);
        reset(g);
        let Some(&s) = BACKOFF.get(k) else { break };
        log(&format!("{what}: failed, again in {s} s"));
        let end = Instant::now() + Duration::from_secs(s);
        while Instant::now() < end {
            check_abort();
            ms(200);
        }
    }
    let text = format!("{what}: failed {} times, skipped", BACKOFF.len() + 1);
    log(&text);
    crate::report::event("error", &text, img.as_ref());
    None
}

/// Closes whatever is open and opens the Market fresh (Alt+Y always opens it on Search Market, filters reset).
pub fn fresh_market(g: &mut Game) -> bool {
    close_market(g);
    for _ in 0..3 {
        g.key("alt+y");
        if wait(g, 10.0, |img| {
            market_open(img) && looks(img, "market_header")
        })
        .is_some()
        {
            return true;
        }
        // perhaps the game menu is up
        g.key("esc");
        ms(800);
    }
    log("the Market did not open");
    false
}

/// Clicks `open`, then `item`, until `ok` holds of the screen.
pub fn pick(
    g: &mut Game,
    open: (i32, i32),
    scroll: Option<(i32, i32, i32)>,
    item: (i32, i32),
    ok: impl Fn(&RgbaImage) -> bool,
) -> bool {
    for _ in 0..4 {
        g.click(open.0, open.1);
        ms(700);
        if let Some((x, y, n)) = scroll {
            g.scroll(x, y, -40);
            ms(200);
            if n > 0 {
                g.scroll(x, y, n);
                ms(300);
            }
        }
        g.click(item.0, item.1);
        ms(300);
        if wait(g, 2.0, &ok).is_some() {
            return true;
        }
        g.move_to(1700, 1000);
        ms(300);
    }
    false
}

// grey with alpha: transparent pixels (a mask over a translucent element's changing background) are not compared
fn parse_ref((file, bytes): (String, Vec<u8>)) -> (image::GrayAlphaImage, i32, i32) {
    let stem = file.rsplit_once('.').unwrap().0;
    let (x, y) = stem.split_once('@').unwrap().1.split_once('_').unwrap();
    (
        image::load_from_memory(&bytes).unwrap().to_luma_alpha8(),
        x.parse().unwrap(),
        y.parse().unwrap(),
    )
}

fn ref_file(name: &str) -> (image::GrayAlphaImage, i32, i32) {
    parse_ref(crate::assets::find("refs", name).unwrap_or_else(|| panic!("no reference {name}")))
}

// the crop and its alternates (`<name>~<variant>@x_y.png`, e.g. the same button under a watermark)
fn ref_files(name: &str) -> Vec<(image::GrayAlphaImage, i32, i32)> {
    let v: Vec<_> = crate::assets::variants("refs", name)
        .into_iter()
        .map(parse_ref)
        .collect();
    assert!(!v.is_empty(), "no reference {name}");
    v
}

fn grey(img: &RgbaImage, x: i32, y: i32) -> f64 {
    let p = img.get_pixel(x as u32, y as u32);
    p[0].max(p[1]).max(p[2]) as f64
}

/// Where a reference crop was taken.
pub fn ref_at(name: &str) -> (i32, i32) {
    let (_, x, y) = ref_file(name);
    (x, y)
}

/// How far the screen is from a reference crop (mean difference a pixel, best over a pixel's shift and the crop's
/// alternates), moved down by `dy`.
pub fn ref_distance(img: &RgbaImage, name: &str, dy: i32) -> f64 {
    ref_files(name)
        .iter()
        .map(|(r, x0, y0)| distance(img, r, *x0, y0 + dy))
        .fold(f64::MAX, f64::min)
}

/// Where on the screen a reference crop is, for a window that can be dragged, as an offset from the crop's own
/// place. By the screen scanner's template matcher: unlike `looks` it does not mind what shows through the window.
pub fn find(img: &RgbaImage, name: &str) -> Option<(i32, i32)> {
    let (r, x0, y0) = ref_file(name);
    let one = |data: RgbaImage| OneIconConfig {
        offset: Rect::screen((0.0, 0.0), data.width() as f64, data.height() as f64, 1080),
        data,
        name: String::new(),
        tag: String::new(),
        required_confidence: None,
    };
    let template = image::DynamicImage::ImageLumaA8(r).to_rgba8();
    let (at, score, _) = template_match(&one(template), &one(img.clone()))?;
    let (x, y) = (at.top_left.0.round() as i32, at.top_left.1.round() as i32);
    (score >= DEFAULT_TEMPLATE_MATCHING_CONFIDENCE).then_some((x - x0, y - y0))
}

/// Mean difference a pixel between the screen at (x0, y0) and a grey crop's opaque pixels, best over a pixel's shift.
pub fn distance(img: &RgbaImage, r: &image::GrayAlphaImage, x0: i32, y0: i32) -> f64 {
    let mut best = f64::MAX;
    for (sx, sy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
        let (mut sum, mut n) = (0.0, 0);
        for (x, y, p) in r.enumerate_pixels().filter(|p| p.2[1] > 0) {
            sum += (grey(img, x0 + x as i32 + sx, y0 + y as i32 + sy) - p[0] as f64).abs();
            n += 1;
        }
        best = best.min(sum / n.max(1) as f64);
    }
    best
}

// a distance under this is a match
const MATCH: f64 = 14.0;

/// Whether the screen shows what a reference crop shows.
pub fn looks(img: &RgbaImage, name: &str) -> bool {
    ref_distance(img, name, 0) < MATCH
}

pub fn looks_at(img: &RgbaImage, name: &str, dy: i32) -> bool {
    ref_distance(img, name, dy) < MATCH
}

/// `looks` for what has no fixed place: the crop compared at (x, y).
pub fn looks_xy(img: &RgbaImage, name: &str, x: i32, y: i32) -> bool {
    ref_files(name)
        .iter()
        .any(|(r, _, _)| distance(img, r, x, y) < MATCH)
}

/// Saves a reference crop as <profile>/refs/<name>@<x>_<y>.png, as max-channel grey.
pub fn save_ref(img: &RgbaImage, name: &str, x: u32, y: u32, w: u32, h: u32) {
    let dir = crate::assets::profile().join("refs");
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with(&format!("{name}@"))
        {
            std::fs::remove_file(p).unwrap();
        }
    }
    grey_crop(img, x, y, w, h)
        .save(dir.join(format!("{name}@{x}_{y}.png")))
        .unwrap();
}

pub fn grey_crop(img: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> image::GrayImage {
    image::GrayImage::from_fn(w, h, |i, j| {
        image::Luma([grey(img, (x + i) as i32, (y + j) as i32) as u8])
    })
}

/// Like `distance`, but only over pixels that are ink (bright) in either, so small differences in text count.
pub fn ink_distance(img: &RgbaImage, r: &image::GrayImage, x0: i32, y0: i32) -> f64 {
    let mut best = f64::MAX;
    for (sx, sy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
        let (mut sum, mut n) = (0.0, 0);
        for (x, y, p) in r.enumerate_pixels() {
            let (a, b) = (
                grey(img, x0 + x as i32 + sx, y0 + y as i32 + sy),
                p[0] as f64,
            );
            if a.max(b) >= 110.0 {
                sum += (a - b).abs();
                n += 1;
            }
        }
        best = best.min(sum / n.max(1) as f64);
    }
    best
}

/// Reads a value that a popup may cover, taking a new screenshot between tries.
pub fn steady<T>(
    g: &mut Game,
    what: &str,
    f: impl Fn(&RgbaImage) -> Result<T, String>,
) -> Option<T> {
    let mut img = g.shot(None);
    for attempt in 0..4 {
        match f(&img) {
            Ok(v) => return Some(v),
            Err(e) => {
                if attempt == 3 {
                    log(&format!("could not read {what}: {e:?}"));
                    keep(&img, what);
                    return None;
                }
                ms(2500);
                img = g.shot(None);
            }
        }
    }
    None
}
