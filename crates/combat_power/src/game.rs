//! The game apart from who plays it: an account's state, everything that can be done in it, what that costs and how
//! its luck falls. A policy (`policies.rs`) sees the state and names an act; it never sees luck to come, so any policy
//! can be scored (research/combat-power-gate/README.md, "The game apart from the policies"). Rules are Part 2's in Korea.
use crate::accounts::{Account, Uncut};
use crate::astrogems::cut::Cutting;
use crate::astrogems::packer::Pack;
use crate::astrogems::run::{Buyer, Held};
use crate::astrogems::ways::{BOUGHT, start_of, types};
use crate::astrogems::{Core, Gem, Wearer, buy};
use crate::character::{Character, TREASURES};
use crate::cp::Part;
use crate::gate::{Levels, Need, PIECES, Runs, SLOTS, Sure, by_worth};
use crate::honing::{FULL, Upgrade};
use crate::infusion::{CORES, GOLD, PHASES, SETS};
use crate::luck::Luck;
use crate::parts::{self, Kind, Line};
use crate::polishing::{self, CopyStep, Opened, STONES, lines_part, stone_kind};
use crate::purchases;
use crate::skill_gems;
use crate::sources::Sources;
use crate::system::{
    ACCESSORY_CORE, Amounts, FUSION, HONED, Lots, Market, Stock, TREASURE_CORE, Whole, cut, spent,
};
use crate::tables::{Role, TABLES};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// of a rolled line, what a controller changes
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Kind,
    Grade,
}

/// Everything that can be done. Pieces are by `PIECES`, infusion slots by `SLOTS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// a piece, with so much juice
    Tap(usize, usize),
    Infuse(usize),
    /// a line of what was rolled, with a controller
    Alter(usize, usize, What),
    /// what was rolled takes the place of the saved lines
    Save(usize),
    /// a slot and a grade: an owned scroll, else one off the market
    Scroll(usize, usize),
    /// skill gems worn after it, levels ascending
    Gems([u8; 11]),
    /// five relic books: a step of an engraving
    Book(usize),
    /// a level of an engraving's slot, for manuals
    Manual(usize),
    /// takes one of the ways of `Owned::sources` so many times
    Open(usize, usize),
    /// a piece by name, with an owned copy
    Polish(&'static str),
    /// a polishing line, for a tuning stone
    Tune(usize),
    /// Buys one uncut astrogem for a side and cuts it by a way in the book, which says its kind. Thrown away if it adds nothing,
    /// or if asked for kept as a spare, if it is better than those there are. Its cutting costs what it does on average.
    Buy(usize, usize, bool),
    /// cuts an owned one so, not begun yet
    Cut(usize, usize, bool),
    /// buys an uncut astrogem and opens it: side, base cost, rarity
    Uncut(usize, usize, usize),
    /// draws the options of an uncut astrogem
    Look(usize),
    Process(usize),
    Reroll(usize),
    /// for a ticket
    Reset(usize),
    /// done with it: it joins the grid
    Finish(usize),
    /// the next stretch of a run of buying astrogems played beforehand, by this rule
    Run(usize),
}

/// lines rolled and not saved yet, and how often they can still be altered
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolled {
    pub lines: [Line; 3],
    pub left: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Infused {
    pub phase: usize,
    pub xp: u32,
    pub saved: [Line; 3],
    pub rolled: Option<Rolled>,
}

/// What is owned at the start beside the character. Free to use and worth nothing left over.
#[derive(Clone, Default)]
pub struct Owned {
    pub stock: Stock,
    pub sources: Sources,
    /// tuning stones, as `STONES`
    pub stones: [usize; 4],
    /// unpolished copies by piece
    pub copies: HashMap<String, usize>,
    pub uncut: Vec<Cutting>,
    /// reset tickets
    pub resets: usize,
    /// of accessories and of treasures
    pub controllers: [usize; 2],
    pub manuals: usize,
    /// "seal", "necklace", "earring", "ring" or "bracelet", and the grade
    pub scrolls: Vec<(&'static str, usize)>,
    /// Artisan's (bp) and phase xp at the start
    pub artisan: [usize; 8],
    pub xp: [u32; 8],
}

impl Owned {
    /// a stock, and of an account's made-up things those the planner doesn't know
    pub fn of(a: &Account, stock: Stock) -> Owned {
        let cut = |u: &Uncut| Cutting::new(u.side, u.base, u.rarity, u.effects);
        Owned {
            stock,
            stones: a.stones,
            copies: a.copies.clone(),
            uncut: a.uncut.iter().map(cut).collect(),
            ..Owned::default()
        }
    }
}

/// crystals for a controller, of an accessory and of a treasure, and how many a week are sold
const CONTROLLER: [f64; 2] = [35.0, 100.0];
const A_WEEK: usize = 3;
const ALTERATIONS: usize = 3;

#[derive(Clone)]
pub struct State {
    pub gold: f64,
    /// everything the character has
    pub total: Part,
    pub levels: Levels,
    /// in bp of failed rates, as `FULL`
    pub artisan: [usize; 8],
    pub slots: [Infused; 8],
    /// skill gems, levels ascending
    pub gems: Vec<usize>,
    /// name, slot level, relic step
    pub engravings: Vec<(String, usize, usize)>,
    pub lines: Vec<Opened>,
    /// polishing still open, in order
    pub steps: Vec<CopyStep>,
    pub owned: Owned,
    /// what of the stock isn't free, as the market's
    lots: [Lots; HONED],
    /// materials used so far, owned or bought
    pub used: Amounts,
    /// things bought whole under the market's price, as the market's
    pub whole: Whole,
    /// controllers that can still be bought
    pub for_sale: [usize; 2],
    /// finished astrogems, by side; with a buyer only those worn and a few spares
    pub grid: [Vec<Gem>; 2],
    /// how often it changed
    pub changed: usize,
    /// what the grid gives
    grid_part: Part,
    /// % CP gained by gems cut one by one
    cut: f64,
    /// the run of buying astrogems: rule, which run, and the next stretch
    pub run: Option<(usize, usize, usize)>,
    /// % CP gained by sure upgrades
    sure: f64,
    /// chance that a piece's level had not come by now
    kept: [f64; 8],
    /// by what luck is of, how often it was asked for
    asked: [u32; 256],
}

/// What is still to pay by % CP needed, to take luck off by. Any one does; a bad one leaves more luck in.
#[derive(Clone)]
pub enum Guess {
    /// by the cheapest sure upgrades
    Sure(Need),
    /// gold for 1% CP
    Price(f64),
}

/// kinds of luck, each taken off by itself
pub const LUCKS: usize = 6;
const TAPS: usize = 0;
const MATERIALS: usize = 1;
const PHASE: usize = 2;
const LINES: usize = 3;
const GEMS: usize = 4;
/// of a gem, by its price in the end: it can be worth more than it adds now, or be replaced soon
const GEMS_END: usize = 5;

/// what a play came to
#[derive(Clone, Copy, Debug)]
pub struct Paid {
    pub gold: f64,
    /// luck in it by kind, by the guess
    pub off: [f64; LUCKS],
    /// false: the target was not reached, whatever it paid
    pub reached: bool,
    pub acts: usize,
}

impl Paid {
    pub fn score(&self, take: &[f64; LUCKS]) -> f64 {
        self.gold - (0..LUCKS).map(|k| take[k] * self.off[k]).sum::<f64>()
    }
}

/// by Artisan's in units: gold to a level's end by the best juice, and that juice
type Level = Rc<Vec<(f64, usize)>>;
/// the character without a slot, by phase ln CP with every set in it, and the sets from bad to good
type Worths = (Part, [Option<Rc<Vec<f64>>>; PHASES], Option<Rc<Vec<usize>>>);

pub struct Game<'a> {
    pub state: State,
    pub market: &'a Market,
    pub role: Role,
    pub orb: f64,
    /// ln CP to reach
    target: f64,
    start: State,
    cores: [Core; 6],
    runs: &'a Runs,
    guess: Guess,
    luck: Luck,
    off: [f64; LUCKS],
    /// who buys and cuts gems by the book, and the grid at the start and now, as it sees them
    buyer: Option<&'a Buyer<'a>>,
    held: [Option<Rc<Held<'a>>>; 2],
    levels: RefCell<HashMap<(usize, usize, usize), Level>>,
    worths: RefCell<[Option<Worths>; 8]>,
}

/// % CP short of the target that counts as there: rounding
const ENOUGH: f64 = 1e-7;

fn scroll_kind(slot: usize) -> &'static str {
    match SLOTS[slot] {
        "earring1" | "earring2" => "earring",
        "ring1" | "ring2" => "ring",
        name => name,
    }
}

fn treasure(slot: usize) -> bool {
    TREASURES.contains(&SLOTS[slot])
}

impl<'a> Game<'a> {
    /// to `need` % CP more than the character has
    pub fn new(
        c: &Character,
        owned: Owned,
        market: &'a Market,
        runs: &'a Runs,
        need: f64,
        guess: Guess,
    ) -> Game<'a> {
        let (_, cores, grid) = buy::worn(c);
        let (total, orb) = (c.total(), c.orb());
        let slots = std::array::from_fn(|k| {
            let (phase, lines) = c.infused(SLOTS[k]);
            Infused {
                phase,
                xp: owned.xp[k],
                saved: lines.try_into().unwrap_or([Line(Kind::None, 0); 3]),
                rolled: None,
            }
        });
        let start = State {
            gold: 0.0,
            total,
            levels: PIECES.map(|p| c.slots[p].1 as u8),
            artisan: owned.artisan,
            slots,
            gems: purchases::worn(c),
            engravings: c.engravings.clone(),
            lines: c.opened(),
            steps: polishing::steps(c),
            owned,
            lots: market.lots.clone(),
            used: Amounts::default(),
            whole: market.whole.clone(),
            for_sale: [A_WEEK; 2],
            grid,
            changed: 0,
            grid_part: c.grid(),
            cut: 0.0,
            run: None,
            sure: 0.0,
            kept: [1.0; 8],
            asked: [0; 256],
        };
        Game {
            state: start.clone(),
            market,
            role: c.role(),
            orb,
            target: total.cp(orb).ln() + need / 100.0,
            start,
            cores,
            runs,
            guess,
            luck: Luck::new(0, 0),
            off: [0.0; LUCKS],
            buyer: None,
            held: [None, None],
            levels: Default::default(),
            worths: Default::default(),
        }
    }

    /// So that gems can be bought and cut by the book. The buyer has to be of this character: it packs the grid by what
    /// the character had at the start, which is hardly another than by what it has now.
    pub fn buying(mut self, buyer: &'a Buyer<'a>) -> Game<'a> {
        let pack = Pack::new(buyer.wearer, &buyer.cores, &self.start.grid);
        let held = Rc::new(buyer.held(&self.start.grid, pack, self.price()));
        self.buyer = Some(buyer);
        self.held = [Some(held.clone()), Some(held)];
        self
    }

    /// gems as the buyer has them now, and it
    pub fn gems(&self) -> Option<(&'a Buyer<'a>, &Held<'a>)> {
        self.buyer.zip(self.held[1].as_deref())
    }

    /// gold that the guess has the next 1% CP at
    fn price(&self) -> f64 {
        let next = self.need().clamp(1e-3, 1.0);
        ((self.to_pay(0.0) - self.to_pay(next)) / next).max(1.0)
    }

    /// Puts a gem into the grid, if that is any better.
    fn put(&mut self, side: usize, gem: Gem) {
        self.state.changed += 1;
        self.state.grid[side].push(gem);
        let part = if let Some((buyer, held)) = self.gems() {
            let pack = held.pack.near(&self.state.grid);
            let held = buyer.held(&self.state.grid, pack, self.price());
            let part = held.pack.part();
            self.state.grid = held.gems.clone();
            self.held[1] = Some(Rc::new(held));
            part
        } else {
            let s = &self.state;
            let wearer = Wearer::new(self.role, s.total - s.grid_part, self.orb);
            Pack::new(&wearer, &self.cores, &s.grid).part()
        };
        // nobody puts on a worse one
        let more = part - self.state.grid_part;
        let gain = self.gain(more);
        if gain > 0.0 {
            self.state.total += more;
            self.state.grid_part += more;
            self.state.cut += gain;
        }
    }

    /// One gem cut by a way, from these start effects or as bought.
    fn cut_by(&mut self, side: usize, way: usize, start: usize, spares: bool) {
        let (buyer, held) = self.gems().unwrap();
        let w = &buyer.book.0[way];
        let (law, gains) = (&w.law[start], &held.gains[side][w.base]);
        let gems = &types(w.base).gems;
        let price = self.price();
        let cap = buyer.cap(price);
        let rates = cap.rates(&held.gems);
        let least = buyer.least_spare(held, side, cap, &rates[side]);
        let use_of = |i: &usize| {
            law[*i] > 0.0
                && (gains[*i] > 0.0 || spares && cap.price(side, &rates[side], &gems[*i]) > least)
        };
        // from no use to the best, so that the same luck is about as good whatever the grid
        let mut kept: Vec<usize> = (0..law.len()).filter(use_of).collect();
        kept.sort_by(|a, b| gains[*a].total_cmp(&gains[*b]));
        let mut p: Vec<f64> = kept.iter().map(|i| law[*i] as f64).collect();
        p.insert(0, (1.0 - p.iter().sum::<f64>()).max(0.0));
        let none = self.to_pay(0.0);
        let pay = kept.iter().map(|i| self.to_pay(gains[*i] as f64));
        let now: Vec<f64> = std::iter::once(none).chain(pay).collect();
        let worth = |i: &usize| -cap.worth(side, &rates[side], &gems[*i]) * price / cap.g;
        let end: Vec<f64> = std::iter::once(0.0).chain(kept.iter().map(worth)).collect();
        self.state.gold += w.gold[start];
        let x = self.ask(204);
        let came = self.draw(GEMS, x, &p, &now);
        self.off[GEMS_END] += self.luck.lucky(&p, &end, came);
        if came > 0 {
            self.put(side, gems[kept[came - 1]]);
        }
    }

    /// the same from the start with other luck
    pub fn again(&mut self, luck: Luck) {
        (self.state, self.luck, self.off) = (self.start.clone(), luck, [0.0; LUCKS]);
        self.held[1] = self.held[0].clone();
    }

    pub fn ln_cp(&self, part: Part) -> f64 {
        part.cp(self.orb).ln()
    }

    /// % CP that something would add
    pub fn gain(&self, more: Part) -> f64 {
        100.0 * (self.ln_cp(self.state.total + more) - self.ln_cp(self.state.total))
    }

    /// % CP still needed
    pub fn need(&self) -> f64 {
        100.0 * (self.target - self.ln_cp(self.state.total))
    }

    pub fn reached(&self) -> bool {
        self.need() <= ENOUGH
    }

    /// a piece's next level
    pub fn upgrade(&self, piece: usize) -> Upgrade {
        Upgrade::new(
            Character::honed(PIECES[piece]),
            self.state.levels[piece] as usize,
        )
    }

    /// Mean gold to the end of the level a piece is at by the best juice, with materials at the market's price but
    /// those of `free` (by bit), from this Artisan's; and the juice.
    fn left(&self, piece: usize, artisan: usize, free: usize) -> (f64, usize) {
        let up = self.upgrade(piece);
        let key = (piece.min(2), self.state.levels[piece] as usize, free);
        let mut known = self.levels.borrow_mut();
        let by = known.entry(key).or_insert_with(|| {
            let price: Amounts =
                std::array::from_fn(|m| self.market.materials[m] * (free >> m & 1 ^ 1) as f64);
            let best = up.best(&price);
            let at = (0..FULL + up.unit()).step_by(up.unit());
            Rc::new(at.map(|a| (best.gold(a), best.juice(a))).collect())
        });
        by[artisan.div_ceil(up.unit()).min(by.len() - 1)]
    }

    /// what the level a piece is at still costs with everything bought, and the juice for its next tap
    pub fn finish(&self, piece: usize) -> (f64, usize) {
        let (gold, juice) = self.left(piece, self.state.artisan[piece], 0);
        (gold, if self.sure(piece) { 0 } else { juice })
    }

    /// whether a piece's next tap succeeds for sure
    pub fn sure(&self, piece: usize) -> bool {
        self.state.artisan[piece] >= FULL
    }

    fn part_of(&self, slot: usize) -> Part {
        let s = &self.state.slots[slot];
        parts::infusion(treasure(slot), s.phase, &s.saved)
    }

    /// % CP over now by set of lines, if a slot were at this phase
    pub fn worth(&self, slot: usize, phase: usize) -> Vec<f64> {
        let now = self.ln_cp(self.state.total);
        let all = self.ln_cps(slot, phase);
        all.iter().map(|x| 100.0 * (x - now)).collect()
    }

    fn ln_cps(&self, slot: usize, phase: usize) -> Rc<Vec<f64>> {
        let others = self.state.total - self.part_of(slot);
        let mut known = self.worths.borrow_mut();
        let one = known[slot].get_or_insert_with(|| (others, Default::default(), None));
        if one.0 != others {
            *one = (others, Default::default(), None);
        }
        let all = one.1[phase - 1].get_or_insert_with(|| {
            let base = others + parts::phase(treasure(slot), phase);
            let line = |l: &Line| parts::line(treasure(slot), *l, phase);
            let of = |s: &[Line; 3]| self.ln_cp(base + s.iter().map(line).sum());
            Rc::new(SETS.lines.iter().map(of).collect())
        });
        all.clone()
    }

    fn order(&self, slot: usize) -> Rc<Vec<usize>> {
        let top = self.worth(slot, PHASES);
        let mut known = self.worths.borrow_mut();
        let one = known[slot].as_mut().unwrap();
        one.2.get_or_insert_with(|| Rc::new(by_worth(&top))).clone()
    }

    /// % CP that saving what a slot has rolled would add
    pub fn rolled(&self, slot: usize) -> Option<f64> {
        let s = &self.state.slots[slot];
        let new = parts::infusion(treasure(slot), s.phase, &s.rolled?.lines);
        Some(self.gain(new - self.part_of(slot)))
    }

    /// gold of an infusion with every core bought
    pub fn infusion_gold(&self, slot: usize) -> f64 {
        let t = treasure(slot) as usize;
        GOLD[t] + CORES * self.market.materials[[ACCESSORY_CORE, TREASURE_CORE][t]]
    }

    /// gold of a scroll, and % CP it would add; none where it is neither owned nor sold
    pub fn scroll(&self, slot: usize, grade: usize) -> Option<(f64, f64)> {
        let (phase, lines) = parts::scroll(SLOTS[slot], grade)?;
        let kind = scroll_kind(slot);
        let mine = |x: &&(&str, usize, f64)| (x.0, x.1) == (SLOTS[slot], grade);
        let gold = if self.state.owned.scrolls.contains(&(kind, grade)) {
            0.0
        } else if let Some(x) = self.state.whole.scrolls.iter().find(mine) {
            x.2
        } else {
            self.market.scrolls.get(kind)?[grade - 1]
        };
        let new = parts::infusion(treasure(slot), phase, &lines);
        Some((gold, self.gain(new - self.part_of(slot))))
    }

    /// Everything bought for sure in one step, with its gold and what it adds: each skill gem a level up, and books.
    pub fn sold(&self) -> Vec<(Act, f64, Part)> {
        let s = &self.state;
        let mut all = vec![];
        for k in 0..s.gems.len() {
            // one of those alike: a level up, or to one that is owned
            if s.gems.get(k + 1) == Some(&s.gems[k]) {
                continue;
            }
            for l in s.gems[k] + 1..=12 {
                if l > s.gems[k] + 1 && s.whole.gems[l - 1] == 0 && s.whole.bound[l - 1].is_empty()
                {
                    continue;
                }
                let mut to = s.gems.clone();
                to[k] = l;
                to.sort();
                let prices = (&self.market.gems, &s.whole);
                let gold = skill_gems::cost(prices, &s.gems, &to);
                let part = purchases::gem(l) - purchases::gem(s.gems[k]);
                all.push((Act::Gems(std::array::from_fn(|i| to[i] as u8)), gold, part));
            }
        }
        for (k, (name, level, step)) in s.engravings.iter().enumerate() {
            let gold = self.book_gold(k);
            if *step < 4 && gold.is_finite() {
                let at = |s| parts::engraving(self.role, name, s, *level);
                all.push((Act::Book(k), gold, at(step + 1) - at(*step)));
            }
        }
        all
    }

    /// of the next step of an engraving; infinite if there aren't enough books
    fn book_gold(&self, k: usize) -> f64 {
        let (name, none) = (&self.state.engravings[k].0, vec![]);
        let lots = self.state.whole.books.get(name).unwrap_or(&none);
        purchases::books_cost(self.market.books.get(name), lots, 5)
    }

    fn controller_gold(&self, t: usize) -> f64 {
        // a pheon is 8.5 crystals
        CONTROLLER[t] * self.market.pheon / 8.5
    }

    pub fn legal(&self, act: &Act) -> bool {
        let (s, own) = (&self.state, &self.state.owned);
        let cut = |i: &usize| own.uncut.get(*i).filter(|_| s.run.is_none());
        match act {
            Act::Tap(i, juice) => s.levels[*i] < 25 && *juice <= self.upgrade(*i).juice,
            Act::Infuse(_) => true,
            Act::Alter(k, ..) => {
                let t = treasure(*k) as usize;
                s.slots[*k].rolled.is_some_and(|r| r.left > 0)
                    && own.controllers[t] + s.for_sale[t] > 0
            }
            Act::Save(k) => s.slots[*k].rolled.is_some(),
            Act::Scroll(k, grade) => self.scroll(*k, *grade).is_some(),
            Act::Gems(to) => to.is_sorted() && to[10] <= 12 && s.gems.len() == 11,
            Act::Book(k) => s.engravings[*k].2 < 4 && self.book_gold(*k).is_finite(),
            Act::Manual(k) => {
                let costs = TABLES.engraving_slots.cost_to_level_1_to_7.manuals;
                (costs.get(s.engravings[*k].1)).is_some_and(|n| own.manuals >= *n)
            }
            Act::Open(way, times) => *times <= own.sources.most(*way, &own.sources.limits),
            Act::Polish(name) => {
                own.copies.get(*name).is_some_and(|n| *n > 0)
                    && s.steps.iter().any(|x| x.slot == *name)
            }
            Act::Tune(i) => {
                let line = &s.lines[*i];
                own.stones[stone_kind(&line.slot)] > 0 && !polishing::is_best(line)
            }
            Act::Buy(side, way, _) => {
                let way = self.buyer.and_then(|b| b.book.0.get(*way).map(|w| (b, w)));
                s.run.is_none()
                    && way.is_some_and(|(b, w)| b.prices[*side][w.base][w.rarity].is_finite())
            }
            Act::Cut(i, way, _) => {
                let way = self.buyer.and_then(|b| b.book.0.get(*way));
                cut(i).zip(way).is_some_and(|(c, w)| {
                    !c.begun() && c.drawn == 0 && (c.base, c.rarity) == (w.base, w.rarity)
                })
            }
            Act::Uncut(side, base, rarity) => {
                s.run.is_none() && buy::prices(self.market)[*side][*base][*rarity].is_finite()
            }
            Act::Look(i) => cut(i).is_some_and(|c| c.drawn == 0 && c.left > 0),
            Act::Process(i) => cut(i).is_some_and(|c| c.drawn == 4),
            Act::Reroll(i) => cut(i).is_some_and(|c| c.can_reroll() && c.drawn == 4),
            Act::Reset(i) => own.resets > 0 && cut(i).is_some_and(|c| c.can_reset()),
            Act::Finish(i) => cut(i).is_some_and(|c| c.begun()),
            Act::Run(rule) => match (s.run, self.runs.by.get(*rule)) {
                (_, None) => false,
                (None, _) => true,
                (Some((r, k, at)), Some(runs)) => r == *rule && at < runs.play[k].len(),
            },
        }
    }

    /// everything that can be done now, but for juice, where only none and all are named, and buying astrogems or cutting
    /// them by the book, which are too many
    pub fn options(&self) -> Vec<Act> {
        let s = &self.state;
        let mut all: Vec<Act> = vec![];
        for i in (0..8).filter(|i| s.levels[*i] < 25) {
            all.extend([Act::Tap(i, 0), Act::Tap(i, self.upgrade(i).juice)]);
        }
        for k in 0..8 {
            all.extend([Act::Infuse(k), Act::Save(k)]);
            all.extend((0..3).flat_map(|l| [What::Kind, What::Grade].map(|w| Act::Alter(k, l, w))));
            all.extend((1..=21).map(|grade| Act::Scroll(k, grade)));
        }
        all.extend(self.sold().into_iter().map(|x| x.0));
        all.extend((0..s.engravings.len()).map(Act::Manual));
        all.extend((0..s.owned.sources.ways.len()).map(|w| Act::Open(w, 1)));
        all.extend(STONES.into_iter().flatten().map(|name| Act::Polish(name)));
        all.extend((0..s.lines.len()).map(Act::Tune));
        let cut = [
            Act::Look,
            Act::Process,
            Act::Reroll,
            Act::Reset,
            Act::Finish,
        ];
        all.extend((0..s.owned.uncut.len()).flat_map(|i| cut.map(|act| act(i))));
        all.extend((0..self.runs.by.len()).map(Act::Run));
        all.retain(|a| self.legal(a));
        all
    }

    /// even over 0 to 1, by what it is of and how often that was asked for
    fn ask(&mut self, what: usize) -> f64 {
        self.state.asked[what] += 1;
        self.luck.of(what as u64, self.state.asked[what] as u64 - 1)
    }

    fn draw(&mut self, kind: usize, x: f64, p: &[f64], guess: &[f64]) -> usize {
        let i = self.luck.choose(x, p);
        self.off[kind] += self.luck.lucky(p, guess, i);
        i
    }

    /// what would still be to pay with this much more CP
    fn to_pay(&self, gain: f64) -> f64 {
        let need = self.need() - gain;
        if need <= 0.0 {
            return 0.0;
        }
        match &self.guess {
            Guess::Price(gold) => gold * need,
            Guess::Sure(curve) => {
                let end = (curve.0.len() - 1) as f64 * crate::gate::STEP;
                let at = |x: f64| curve.at(x.min(end));
                at(self.state.sure + need) - at(self.state.sure)
            }
        }
    }

    /// uses materials, owned ones first
    fn pay(&mut self, gold: f64, used: &Amounts) {
        let s = &mut self.state;
        let paid = |m: usize| {
            let lots = s.lots.get(m).map_or(&[][..], |lots| lots);
            spent(self.market.materials[m], lots, s.owned.stock.0[m], used[m])
        };
        s.gold += gold + (0..used.len()).map(paid).sum::<f64>();
        s.owned.stock = s.owned.stock.less(used);
        (s.used.iter_mut().zip(used)).for_each(|(a, b)| *a += b);
    }

    fn add_sure(&mut self, more: Part) {
        self.state.sure += self.gain(more);
        self.state.total += more;
    }

    /// Does it. Panics if that is against the rules.
    pub fn act(&mut self, act: Act) {
        assert!(self.legal(&act), "{act:?} can't be done");
        match act {
            Act::Tap(i, juice) => self.tap(i, juice),
            Act::Infuse(k) => {
                let t = treasure(k) as usize;
                let mut used = Amounts::default();
                used[[ACCESSORY_CORE, TREASURE_CORE][t]] = CORES;
                self.pay(GOLD[t], &used);
                self.infuse(k);
            }
            Act::Alter(k, line, what) => {
                let t = treasure(k) as usize;
                let s = &mut self.state;
                if s.owned.controllers[t] > 0 {
                    s.owned.controllers[t] -= 1;
                } else {
                    s.for_sale[t] -= 1;
                    self.state.gold += self.controller_gold(t);
                }
                self.alter(k, line, what);
            }
            Act::Save(k) => {
                let lines = self.state.slots[k].rolled.unwrap().lines;
                self.reslot(k, |s| (s.saved, s.rolled) = (lines, None));
            }
            Act::Scroll(k, grade) => {
                self.state.gold += self.scroll(k, grade).unwrap().0;
                let mine = &mut self.state.owned.scrolls;
                if let Some(i) = mine.iter().position(|x| *x == (scroll_kind(k), grade)) {
                    mine.remove(i);
                } else {
                    let used = |x: &(&str, usize, f64)| (x.0, x.1) == (SLOTS[k], grade);
                    self.state.whole.scrolls.retain(|x| !used(x));
                }
                // what is rolled and not saved stays
                let (phase, lines) = parts::scroll(SLOTS[k], grade).unwrap();
                self.reslot(k, |s| (s.phase, s.xp, s.saved) = (phase, 0, lines));
            }
            Act::Gems(to) => {
                let to = to.map(|x| x as usize).to_vec();
                let s = &mut self.state;
                s.gold += skill_gems::change(&self.market.gems, &mut s.whole, &s.gems, &to);
                let all = |g: &[usize]| g.iter().map(|l| purchases::gem(*l)).sum::<Part>();
                self.add_sure(all(&to) - all(&self.state.gems));
                self.state.gems = to;
            }
            Act::Book(k) => {
                let (name, level, step) = self.state.engravings[k].clone();
                self.state.gold += self.book_gold(k);
                if let Some(lots) = self.state.whole.books.get_mut(&name) {
                    let units: f64 = lots.iter().map(|lot| lot.0).sum();
                    cut(lots, (units - 5.0).max(0.0));
                }
                let at = |s| parts::engraving(self.role, &name, s, level);
                self.add_sure(at(step + 1) - at(step));
                self.state.engravings[k].2 += 1;
            }
            Act::Manual(k) => {
                let (name, level, step) = self.state.engravings[k].clone();
                let costs = TABLES.engraving_slots.cost_to_level_1_to_7.manuals;
                self.state.owned.manuals -= costs[level];
                let at = |l| parts::engraving(self.role, &name, step, l);
                self.add_sure(at(level + 1) - at(level));
                self.state.engravings[k].1 += 1;
            }
            Act::Open(way, times) => {
                let own = self.state.owned.sources.ways[way].clone();
                let s = &mut self.state;
                s.gold += own.gold * times as f64;
                (own.draws.iter()).for_each(|(l, n)| s.owned.sources.limits[*l] -= n * times);
                for (m, amount) in own.gives.iter().enumerate().filter(|x| *x.1 > 0.0) {
                    let had = &mut s.owned.stock.0[m];
                    // free ones, before what is left of the lots
                    (s.lots.get_mut(m)).map(|lots| cut(lots, *had));
                    *had += amount * times as f64;
                }
                own.items.give(times, &mut s.whole, self.market);
                s.owned.manuals += times * own.items.manuals;
                for (kind, grade, sold) in &own.items.scrolls {
                    assert!(!sold, "a scroll that is for sale has a slot of its own");
                    let kind = ["seal", "necklace", "earring", "ring", "bracelet"]
                        .into_iter()
                        .find(|k| k == kind);
                    (s.owned.scrolls).extend((0..times).map(|_| (kind.unwrap(), *grade)));
                }
            }
            Act::Polish(name) => {
                *self.state.owned.copies.get_mut(name).unwrap() -= 1;
                let s = &mut self.state.steps;
                let step = s.remove(s.iter().position(|x| x.slot == name).unwrap());
                self.state.gold += step.gold;
                self.add_sure(step.part);
                if step.opens {
                    self.line(name, step.place, None);
                }
            }
            Act::Tune(i) => {
                let line = self.state.lines[i].clone();
                self.state.owned.stones[stone_kind(&line.slot)] -= 1;
                self.state.gold += polishing::reroll_gold(&line.slot);
                self.line(&line.slot, line.place, Some(i));
            }
            Act::Buy(side, way, spares) => {
                let buyer = self.buyer.unwrap();
                let w = &buyer.book.0[way];
                self.uncut(buyer.prices[side][w.base][w.rarity], w.rarity);
                self.cut_by(side, way, BOUGHT, spares);
            }
            Act::Cut(i, way, spares) => {
                let c = self.state.owned.uncut.remove(i);
                self.cut_by(c.side, way, start_of(c.effects), spares);
            }
            Act::Uncut(side, base, rarity) => {
                self.uncut(buy::prices(self.market)[side][base][rarity], rarity);
                // any two of the four effects
                let x = self.ask(200);
                let k = self.draw(GEMS, x, &[1.0 / 6.0; 6], &[0.0; 6]);
                let effects = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]][k];
                (self.state.owned.uncut).push(Cutting::new(side, base, rarity, effects));
            }
            Act::Look(i) => self.show(i),
            Act::Process(i) => {
                let c = self.state.owned.uncut[i];
                self.state.gold += c.gold();
                let x = self.ask(201);
                let to = c.processed(self.draw(GEMS, x, &[0.25; 4], &[0.0; 4]));
                let x = self.ask(202);
                let k = self.draw(GEMS, x, &vec![1.0 / to.len() as f64; to.len()], &[0.0; 2]);
                self.state.owned.uncut[i] = to[k];
                if to[k].left > 0 {
                    self.show(i);
                }
            }
            Act::Reroll(i) => {
                self.state.owned.uncut[i].reroll();
                self.show(i);
            }
            Act::Reset(i) => {
                self.state.owned.resets -= 1;
                self.state.owned.uncut[i].reset();
                self.show(i);
            }
            Act::Finish(i) => {
                let c = self.state.owned.uncut.remove(i);
                self.put(c.side, c.finished());
            }
            Act::Run(rule) => self.run(rule),
        }
    }

    /// pays for an uncut astrogem that is this much on the market
    fn uncut(&mut self, price: f64, rarity: usize) {
        let epics = &mut self.state.whole.epics;
        let left: f64 = epics.iter().map(|lot| lot.0).sum();
        if rarity > 0 {
            self.state.gold += price;
            return;
        }
        self.state.gold += spent(price, epics, left, 1.0);
        cut(epics, (left - 1.0).max(0.0));
    }

    fn tap(&mut self, i: usize, juice: usize) {
        let up = self.upgrade(i);
        let sure = self.sure(i);
        let juice = if sure { 0 } else { juice };
        let mut used = Amounts::default();
        used[up.stone_material] = up.stone;
        used[FUSION] = up.fusion;
        used[up.juice_material] = juice as f64;
        self.pay(up.gold, &used);
        let bp = up.unit() * (up.juice + juice);
        let p = if sure { 1.0 } else { bp as f64 / 1e4 };
        // the rest of the level: what of it can't come from owned materials, then those at the market's price
        let own = self.state.owned.stock.0;
        let mask = |m: usize| ((own[m] > 0.0) as usize) << m;
        let free = mask(up.stone_material) | mask(FUSION) | mask(up.juice_material);
        let artisan = self.state.artisan[i] + bp;
        let (gold, all) = (self.left(i, artisan, free).0, self.left(i, artisan, 0).0);
        // one luck a level, however it is tapped
        let level = self.state.levels[i];
        let x = 1.0 - self.luck.of(i as u64, level as u64) / self.state.kept[i];
        let came = self.draw(TAPS, x, &[p, 1.0 - p], &[0.0, gold]);
        self.off[MATERIALS] += self.luck.lucky(&[p, 1.0 - p], &[0.0, all - gold], came);
        if came == 0 {
            (self.state.artisan[i], self.state.kept[i]) = (0, 1.0);
            self.add_sure(up.part);
            self.state.levels[i] += 1;
        } else {
            self.state.artisan[i] = artisan;
            self.state.kept[i] *= 1.0 - p;
        }
    }

    /// changes a slot, and the character with it
    fn reslot(&mut self, k: usize, change: impl FnOnce(&mut Infused)) {
        let old = self.part_of(k);
        change(&mut self.state.slots[k]);
        self.state.total += self.part_of(k) - old;
    }

    /// Whether a phase rises by so much xp, or at once by this chance: phase and xp for each, and the chance.
    fn rises(&self, k: usize, xp: &[u32], pct: &[f64]) -> ([(usize, u32); 2], f64) {
        let s = &self.state.slots[k];
        if s.phase == PHASES {
            return ([(s.phase, 0); 2], 0.0);
        }
        let i = s.phase - 1;
        let xp = s.xp + xp[i];
        let full = xp >= TABLES.infusion.phase.xp_needed_from_phase_1[i];
        let chance = if full { 1.0 } else { pct[i] / 100.0 };
        ([(s.phase + 1, 0), (s.phase, xp)], chance)
    }

    /// % CP over now of each set, and of the saved lines, at a phase
    fn sets(&self, k: usize, phase: usize) -> (Vec<f64>, f64) {
        let saved = SETS.of(&self.state.slots[k].saved);
        let worth = self.worth(k, phase);
        let own = worth[saved];
        (worth, own)
    }

    fn infuse(&mut self, k: usize) {
        let t = &TABLES.infusion.phase;
        let (to, chance) = self.rises(k, &t.infusion_xp, &t.infusion_instant_pct);
        // gold still to pay by set if the better lines are saved, and its mean
        let of = |phase: usize| {
            let (worth, own) = self.sets(k, phase);
            let kept = self.to_pay(own);
            let pay = |w: &f64| if *w > own { self.to_pay(*w) } else { kept };
            let guess: Vec<f64> = worth.iter().map(pay).collect();
            let mean: f64 = guess.iter().zip(&SETS.prob).map(|(g, p)| g * p).sum();
            (worth, own, guess, mean)
        };
        let mut ways = [None, None];
        for i in 0..2 {
            if [chance, 1.0 - chance][i] > 0.0 {
                ways[i] = Some(of(to[i].0));
            }
        }
        let mean = |i: usize| ways[i].as_ref().map_or(0.0, |w: &(_, _, _, f64)| w.3);
        let guess = [mean(0), mean(1)];
        let x = self.ask(100 + 2 * k);
        let i = self.draw(PHASE, x, &[chance, 1.0 - chance], &guess);
        self.reslot(k, |s| (s.phase, s.xp) = to[i]);
        // from bad sets to good ones, those no better than the saved one first: the same luck is about as good
        // whatever is saved
        let (worth, own, guess, _) = ways[i].take().unwrap();
        let (better, no): (Vec<usize>, Vec<usize>) =
            (self.order(k).iter()).partition(|s| worth[**s] > own);
        let order = [no, better].concat();
        let by = |v: &[f64]| -> Vec<f64> { order.iter().map(|s| v[*s]).collect() };
        let x = self.ask(101 + 2 * k);
        let came = order[self.draw(LINES, x, &by(&SETS.prob), &by(&guess))];
        let mut lines = SETS.lines[came];
        // the grade of a line without CP only matters if its kind can be changed
        let t = treasure(k) as usize;
        if self.state.owned.controllers[t] + self.state.for_sale[t] > 0 {
            for line in lines.iter_mut().filter(|l| l.0 == Kind::None) {
                let p = TABLES.infusion.grade_pct_low_to_high.map(|x| x / 100.0);
                let x = self.ask(140 + k);
                line.1 = self.draw(LINES, x, &p, &[0.0; 5]);
            }
        }
        self.state.slots[k].rolled = Some(Rolled {
            lines,
            left: ALTERATIONS,
        });
    }

    fn alter(&mut self, k: usize, line: usize, what: What) {
        let t = &TABLES.infusion;
        let rolled = self.state.slots[k].rolled.unwrap();
        let Line(kind, grade) = rolled.lines[line];
        let pct = |name| t.kind_pct[name];
        let to: Vec<(Line, f64)> = match what {
            What::Kind => {
                let none = pct("mana") + pct("physical_defence") + pct("magic_defence");
                vec![
                    (Line(Kind::None, grade), none),
                    (Line(Kind::MainStat, grade), pct("main_stat")),
                    (Line(Kind::FlatAttack, grade), pct("flat_attack")),
                    (Line(Kind::SkillDamage, grade), pct("skill_damage")),
                    (Line(Kind::SkillPower, grade), pct("skill_power")),
                ]
            }
            What::Grade => (t.grade_pct_low_to_high.iter().enumerate())
                .map(|(g, p)| (Line(kind, g), *p))
                .collect(),
        };
        let lines = |l: Line| {
            let mut lines = rolled.lines;
            lines[line] = l;
            lines
        };
        let p: Vec<f64> = to.iter().map(|x| x.1 / 100.0).collect();
        let of = |phase: usize| -> Vec<f64> {
            let (worth, own) = self.sets(k, phase);
            let pay = |x: &(Line, f64)| self.to_pay(worth[SETS.of(&lines(x.0))].max(own));
            to.iter().map(pay).collect()
        };
        let (next, chance) = self.rises(k, &t.phase.alteration_xp, &t.phase.alteration_instant_pct);
        let guess = next.map(|n| of(n.0));
        let mean = |g: &Vec<f64>| g.iter().zip(&p).map(|(g, p)| g * p).sum::<f64>();
        let means = [mean(&guess[0]), mean(&guess[1])];
        let x = self.ask(120 + 2 * k);
        let i = self.draw(PHASE, x, &[chance, 1.0 - chance], &means);
        self.reslot(k, |s| (s.phase, s.xp) = next[i]);
        let x = self.ask(121 + 2 * k);
        let came = self.draw(LINES, x, &p, &guess[i]);
        self.state.slots[k].rolled = Some(Rolled {
            lines: lines(to[came].0),
            left: rolled.left - 1,
        });
    }

    /// opens a polishing line, or draws one anew
    fn line(&mut self, slot: &str, place: usize, old: Option<usize>) {
        let (lines, p) = polishing::draws(slot, place);
        let flashed = old.is_some_and(|i| self.state.lines[i].line.flash);
        let mut all = self.state.lines.clone();
        let before = lines_part(&all);
        let i = old.unwrap_or(all.len());
        if old.is_none() {
            all.push(Opened {
                slot: slot.to_string(),
                place,
                line: lines[0],
            });
        }
        let parts: Vec<Part> = (lines.iter())
            .map(|l| {
                all[i].line = *l;
                lines_part(&all) - before
            })
            .collect();
        let guess: Vec<f64> = parts.iter().map(|x| self.to_pay(self.gain(*x))).collect();
        let x = self.ask(150);
        let came = self.draw(LINES, x, &p[flashed as usize], &guess);
        all[i].line = lines[came];
        self.state.total += parts[came];
        self.state.lines = all;
    }

    /// four options of an uncut astrogem, one after another
    fn show(&mut self, i: usize) {
        for _ in 0..4 {
            let p = self.state.owned.uncut[i].next();
            let x = self.ask(203);
            let option = self.draw(GEMS, x, &p, &vec![0.0; p.len()]);
            self.state.owned.uncut[i].show(option);
        }
    }

    fn run(&mut self, rule: usize) {
        let runs = &self.runs.by[rule];
        let (_, k, at) = self.state.run.unwrap_or_else(|| {
            let n = runs.play.len();
            // where every way is walked through, a few runs stand for all
            let k = self.luck.nth(n).unwrap_or_else(|| {
                let n = n.min(16);
                self.luck.choose(0.0, &vec![1.0 / n as f64; n])
            });
            let begin = runs.enter(self.state.cut);
            (rule, k, runs.play[k].partition_point(|s| s.from < begin))
        });
        self.state.run = Some((rule, k, at + 1));
        // a run may be over at once
        let Some(s) = runs.play[k].get(at) else {
            return;
        };
        self.state.gold += s.gold;
        let p: Vec<f64> = s.ways.iter().map(|w| w.0).collect();
        let guess: Vec<f64> = s.ways.iter().map(|w| self.to_pay(w.1)).collect();
        // the few runs that stand for all in a walk are not as lucky as any on average
        if !self.luck.walked() {
            self.off[GEMS] += self.luck.lucky(&p, &guess, s.came);
        }
        // of the whole CP, orb and all, which gems don't raise
        let cp = self.state.total.cp(self.orb);
        let up = cp * (s.gain / 100.0).exp() - self.orb;
        self.state.total.log += (up / (cp - self.orb)).ln();
    }

    /// so far
    pub fn paid(&self, acts: usize) -> Paid {
        Paid {
            gold: self.state.gold,
            off: self.off,
            reached: self.reached(),
            acts,
        }
    }

    /// for `every`: whether the play has to stop here
    pub fn over(&self) -> bool {
        self.luck.over()
    }

    /// gives the luck back, to swap it for another
    pub fn swap(&mut self, luck: &mut Luck) {
        std::mem::swap(&mut self.luck, luck);
    }
}

impl Guess {
    pub fn sure(sure: &Sure) -> Guess {
        Guess::Sure(sure.need.clone())
    }
}

/// How much of each kind of luck to take off for the least noise, by regression. Use it on other plays than it is
/// made from, or the mean is off.
pub fn fitted(plays: &[Paid]) -> [f64; LUCKS] {
    let n = plays.len() as f64;
    let mean = plays.iter().map(|p| p.gold).sum::<f64>() / n;
    let mut a = [[0.0; LUCKS + 1]; LUCKS];
    for p in plays {
        for (i, row) in a.iter_mut().enumerate() {
            (0..LUCKS).for_each(|j| row[j] += p.off[i] * p.off[j]);
            row[LUCKS] += p.off[i] * (p.gold - mean);
        }
    }
    // a little less than fits best, and none where there was no luck of a kind
    (0..LUCKS).for_each(|i| a[i][i] = a[i][i] * (1.0 + 2.0 / n) + 1.0);
    for i in 0..LUCKS {
        let row = a[i];
        for (k, other) in a.iter_mut().enumerate().filter(|x| x.0 != i) {
            let by = other[i] / row[i];
            debug_assert!(k != i);
            (i..=LUCKS).for_each(|j| other[j] -= by * row[j]);
        }
    }
    // right would be 1; far from it a few plays unlike the others were fitted
    std::array::from_fn(|i| (a[i][LUCKS] / a[i][i]).clamp(0.0, 2.0))
}

/// The score of every play: each half with as much luck taken off as fits the other half best.
pub fn scores(plays: &[Paid]) -> Vec<f64> {
    let half = |h: usize| -> Vec<Paid> { plays.iter().skip(h).step_by(2).copied().collect() };
    let take = match plays.len() < 40 {
        // the two of a gem tell much the same: one of them
        true => [std::array::from_fn(|k| (k != GEMS_END) as u8 as f64); 2],
        false => [fitted(&half(1)), fitted(&half(0))],
    };
    (plays.iter().enumerate())
        .map(|(i, p)| p.score(&take[i % 2]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astrogems::cap::Cap;
    use crate::astrogems::cut::{Cutter, gem_at};
    use crate::astrogems::ways::{Book, Way};
    use crate::gate::{Rule, Slot, Within, infused};
    use crate::infusion::Keep;
    use crate::items::Items;
    use crate::luck::{Spoil, every};
    use crate::policies::{Again, Cheapest, Gems, Greedy, Mistaken, Policy, mean, play};
    use crate::sources::Way as Source;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    fn account(cp: f64) -> Account {
        let mut all = Account::read().into_iter();
        all.find(|a| a.character.cp.round() == cp).unwrap()
    }

    /// something of everything
    fn rich(a: &Account) -> Owned {
        let mut sources = Sources::default();
        sources.coins(false, 2000);
        sources.coins(true, 900);
        Owned {
            sources,
            resets: 3,
            controllers: [6, 6],
            manuals: 2000,
            scrolls: vec![("seal", 12), ("bracelet", 5), ("ring", 4)],
            ..Owned::of(a, a.stocks[0].stock())
        }
    }

    /// scrolls, books, manuals and skill gems, some bound and some for sale
    fn things(c: &Character) -> Items {
        let books = c.engravings.iter().enumerate();
        Items {
            scrolls: [
                ("ring", 5, true),
                ("earring", 5, true),
                ("necklace", 5, true),
                ("seal", 9, false),
                ("ring", 6, false),
            ]
            .map(|(kind, grade, sold)| (kind.to_string(), grade, sold))
            .to_vec(),
            books: books.map(|(i, e)| (e.0.clone(), [3 * i, 4])).collect(),
            manuals: 250,
            gems: [0, 0, 0, 0, 0, 0, 3, 3, 1, 1, 0, 0],
            bound_gems: [0, 0, 0, 0, 0, 0, 2, 1, 1, 0, 0, 0],
            buy_bound: true,
            worn_bound: std::array::from_fn(|l| {
                purchases::worn(c)
                    .iter()
                    .filter(|x| **x == l + 1)
                    .count()
                    .min(2)
            }),
            ..Items::default()
        }
    }

    /// Boxes opened, what is in them used, and the planner's plays after that, all act by act: the same character and the
    /// same gold as `Sources::open`, `Items::used` and the plays say.
    #[test]
    fn opened_by_the_rules() {
        let (korea, runs) = (Market::korea(), Runs::default());
        for (cp, seed) in [(5003.0, 1), (3590.0, 2), (1602.0, 3), (2558.0, 4)] {
            let c = account(cp).character;
            let mut own = things(&c);
            own.scrolls.retain(|s| !s.2);
            let mut market = korea.clone();
            market.gems.iter_mut().for_each(|p| *p *= 0.2);
            market.whole.worn_bound = own.worn_bound;
            let (name, other) = (c.engravings[1].0.clone(), c.engravings[3].0.clone());
            let item = |items: Items| Source::item(items);
            let mut sources = Sources::default();
            sources.add(1, vec![item(own.clone())]);
            sources.coins(false, 7000);
            let gem = |l: usize| std::array::from_fn(|i| (i + 1 == l) as usize);
            let options = vec![
                item(Items {
                    books: HashMap::from([(name, [2, 0])]),
                    ..Items::default()
                }),
                item(Items {
                    books: HashMap::from([(other, [0, 3])]),
                    manuals: 90,
                    ..Items::default()
                }),
                item(Items {
                    bound_gems: gem(8),
                    ..Items::default()
                }),
                item(Items {
                    gems: gem(7),
                    scrolls: vec![("earring".into(), 4, false)],
                    ..Items::default()
                }),
                Source {
                    gold: 5e3,
                    ..Source::of(FUSION, 60.0)
                },
            ];
            sources.add(12, options);
            let mut rng = StdRng::seed_from_u64(seed);
            let mut times: Vec<usize> = sources
                .ways
                .iter()
                .map(|_| rng.random_range(0..3))
                .collect();
            times[0] = 1;
            assert!(sources.left(&times).is_some());
            let none = Items {
                worn_bound: own.worn_bound,
                ..Items::default()
            };
            let (stock, items, gold) = sources.open(&times, &Stock::default(), &none);
            let (d, after, done) = items.used(&c, &market);
            let owned = Owned {
                sources: sources.clone(),
                ..Owned::default()
            };
            let need = 100.0 * (d.cp / c.cp).ln() + 5.0;
            let guess = || Guess::Price(1e6);
            let mut game = Game::new(&c, owned, &market, &runs, need, guess());
            let open = times.iter().enumerate().filter(|x| *x.1 > 0);
            let first: Vec<Act> = open.map(|(w, n)| Act::Open(w, *n)).chain(done).collect();
            assert!(first.iter().any(|a| matches!(a, Act::Manual(_))));
            let sure = Sure::new(&d, &after, &stock, 2, 6.0);
            let mut slots = crate::gate::slots(&d, &after, true);
            let with = (&sure, &runs, &after, &stock);
            let rule = Rule::new(&d, &mut slots, with);
            for k in 0..4 {
                let mut luck = Luck::new(9, k);
                let left = (0, Within::Never);
                let paid = crate::gate::play(&d, &rule, &mut slots, with, 5.0, left, &mut luck);
                let all: Vec<Act> = first
                    .iter()
                    .copied()
                    .chain(luck.done.iter().copied())
                    .collect();
                let again = play(&mut game, &mut Again(all.iter()), Luck::new(9, k));
                assert!(again.reached && again.acts == all.len(), "{cp}");
                let (a, b) = (again.gold, gold + paid.gold);
                assert!((a / b - 1.0).abs() < 1e-9, "{cp} {k}: {a} {b}");
            }
            // no more than there is
            assert!(!game.legal(&Act::Open(1, 701)) && !game.legal(&Act::Open(0, 1)));
        }
    }

    /// mean, and how far it is off in standard errors
    fn off(all: &[f64], right: f64) -> (f64, f64) {
        let n = all.len() as f64;
        let m = all.iter().sum::<f64>() / n;
        let var = all.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
        (m, (m - right) / (var / n).sqrt().max(1e-9 * right.abs()))
    }

    /// Whatever is done at random, the character is what its levels, lines, gems and steps add up to.
    #[test]
    fn it_all_adds_up() {
        let (market, runs) = (Market::korea(), Runs::default());
        let mut seen = std::collections::HashSet::new();
        for (cp, held) in [
            (5003.0, false),
            (3590.0, false),
            (11227.0, false),
            (7550.0, true),
        ] {
            let mut a = account(cp);
            // on ancient gear lines open
            if held {
                a.character.slots.values_mut().for_each(|s| s.0 = 1800);
            }
            let owned = rich(&a);
            let (c, market, _) = things(&a.character).used(&a.character, &market);
            a.character = c;
            let copies = |s: &State| s.owned.copies.values().sum::<usize>();
            let mut game = Game::new(&a.character, owned, &market, &runs, 1e3, Guess::Price(1e6));
            let sum = |s: &State, role: Role| -> Part {
                let honed = (0..8)
                    .map(|i| parts::honing(Character::honed(PIECES[i]), s.levels[i] as usize));
                let slots = (0..8)
                    .map(|k| parts::infusion(treasure(k), s.slots[k].phase, &s.slots[k].saved));
                let books = (s.engravings.iter()).map(|e| parts::engraving(role, &e.0, e.2, e.1));
                let gems = s.gems.iter().map(|l| purchases::gem(*l));
                let left = s.steps.iter().map(|x| x.part).sum::<Part>();
                honed.chain(slots).chain(books).chain(gems).sum::<Part>() + lines_part(&s.lines)
                    - left
                    + s.grid_part
            };
            for seed in 0..30 {
                game.again(Luck::new(7, seed));
                let mut any = Mistaken::new(Cheapest, 1.0, seed);
                let rest = game.state.total - sum(&game.state, game.role);
                let had = copies(&game.state);
                let mut polished = 0;
                for _ in 0..300 {
                    let Some(act) = any.act(&game) else { break };
                    seen.insert(format!("{act:?}").split('(').next().unwrap().to_string());
                    polished += matches!(act, Act::Polish(_)) as usize;
                    game.act(act);
                }
                let now = game.state.total;
                let again = rest + sum(&game.state, game.role);
                assert!((now.cp(game.orb) / again.cp(game.orb) - 1.0).abs() < 1e-9);
                assert!((now.attack_pct - again.attack_pct).abs() < 1e-6);
                assert_eq!(copies(&game.state) + polished, had);
                assert!(game.state.owned.stock.0.iter().all(|x| *x >= 0.0));
            }
        }
        // but for runs played beforehand, and buying uncut astrogems
        assert_eq!(seen.len(), 16, "{seen:?}");
    }

    /// Buying and cutting gems by a made-up book of few outcomes, every way it can go: the mean score is the mean gold,
    /// with either luck of a gem taken off, by good guesses and senseless ones, and not by wrong chances.
    #[test]
    fn bought_gems_are_scored_right() {
        let (market, runs) = (Market::korea(), Runs::default());
        let a = account(3590.0);
        let mut book = Book::default();
        for base in 0..2 {
            let gems = &types(base).gems;
            // two gems of some use and one hardly of any, in a fifth of the tries each
            let is = |g: &Gem, pt: u32, sum: u32| {
                g.req == 4 + base as u32 && g.pt == pt && g.st.iter().sum::<u32>() == sum
            };
            let at = |pt, sum| gems.iter().position(|g| is(g, pt, sum)).unwrap();
            let mut law = vec![0.0; gems.len()];
            [at(5, 9), at(5, 5), at(3, 2)]
                .iter()
                .for_each(|i| law[*i] = 0.2);
            book.0.push(Way {
                base,
                rarity: 0,
                law: std::array::from_fn(|_| law.clone()),
                gold: [5000.0; 5],
            });
        }
        let mut prices = [[[f64::INFINITY; 3]; 3]; 2];
        prices
            .iter_mut()
            .for_each(|p| (p[0][0], p[1][0]) = (2e4, 3e4));
        let (wearer, cores, worn) = buy::worn(&a.character);
        let buyer = Buyer {
            wearer: &wearer,
            cores,
            prices,
            epics: vec![],
            book: &book,
            caps: std::sync::Arc::new(vec![Cap::new(&wearer, &cores, &worn, &prices, &book, 1e6)]),
            far: 60.0,
            few: std::sync::Arc::new(book.few()),
            found: std::sync::Arc::new(crate::astrogems::plan::Found::new(&book.few())),
            rule: crate::astrogems::run::Rule::Now,
        };
        let owned = Owned {
            uncut: vec![Cutting::new(0, 1, 0, [0, 2])],
            ..Owned::default()
        };
        let guess = Guess::Price(1e6);
        let mut game = Game::new(&a.character, owned, &market, &runs, 6.0, guess).buying(&buyer);
        for (spoil, fair) in [
            (Spoil::No, true),
            (Spoil::Guess, true),
            (Spoil::Chance, false),
        ] {
            let one = |luck: &mut Luck| {
                let mine = std::mem::replace(luck, Luck::new(0, 0));
                let paid = play(&mut game, &mut Gems::new(1e7, Cheapest), mine);
                game.swap(luck);
                paid
            };
            let (mut p, mut gold, mut off, mut ways, mut spread) =
                (0.0, 0.0, [0.0; 2], 0, [0.0; 2]);
            every(5, spoil, one, |q, paid: Paid, _| {
                (p, gold, ways) = (p + q, gold + q * paid.gold, ways + 1);
                for (k, kind) in [GEMS, GEMS_END].into_iter().enumerate() {
                    off[k] += q * paid.off[kind];
                    spread[k] += q * paid.off[kind].abs();
                }
                true
            });
            println!("{spoil:?}: {ways} ways, {gold:.0} gold, luck {off:.1?} of {spread:.0?}");
            assert!((p - 1.0).abs() < 1e-9 && ways > 100 && gold > 1e5);
            assert!(spread.iter().all(|x| *x > 1e3));
            assert_eq!(off.iter().all(|x| x.abs() < 1e-6 * gold), fair);
        }
    }

    /// honing the cheapest level without juice until it is enough costs what those levels do on average
    #[test]
    fn a_known_cost() {
        let (market, runs) = (Market::korea(), Runs::default());
        let c = account(5003.0).character;
        for guess in [Guess::Price(1e5), Guess::Price(1e6)] {
            let mut game = Game::new(&c, Owned::default(), &market, &runs, 3.0, guess);
            let mut right = 0.0;
            while !game.reached() {
                let cost = |i: &usize| mean(&game.upgrade(*i), 0, &game);
                let i = (0..8).min_by(|a, b| cost(a).total_cmp(&cost(b))).unwrap();
                right += cost(&i);
                let part = game.upgrade(i).part;
                game.state.total += part;
                game.state.levels[i] += 1;
            }
            let plays: Vec<Paid> = (0..4000)
                .map(|k| play(&mut game, &mut Cheapest, Luck::new(1, k)))
                .collect();
            let gold: Vec<f64> = plays.iter().map(|p| p.gold).collect();
            let (raw, score) = (off(&gold, right), off(&scores(&plays), right));
            println!("exact {right:.0}, gold {raw:.2?}, score {score:.2?}");
            assert!(raw.1.abs() < 4.0 && score.1.abs() < 4.0);
        }
    }

    /// one slot by its solver, against what the solver says comes of it exactly
    #[test]
    fn infusion_as_solved() {
        let (market, runs) = (Market::korea(), Runs::default());
        let c = account(5003.0).character;
        for (k, g, plays) in [(0, 5e5, 2000), (3, 3e6, 100), (7, 6e6, 100)] {
            let mut slot = Slot::new(&c, SLOTS[k], &market, true, 1e-9);
            for (stop, worth) in slot.chain.stop.iter_mut().zip(&slot.chain.worth) {
                *stop = worth.iter().map(|w| g * w).collect();
            }
            let solved = slot.chain.solve(Keep::Now);
            let right = solved.stats(slot.phase, 0, slot.set);
            let owned = Owned::default();
            let mut game = Game::new(&c, owned, &market, &runs, 100.0, Guess::Price(g));
            let xp = TABLES.infusion.phase.infusion_xp.clone();
            let (mut gold, mut score, mut worth) = (vec![], vec![], vec![]);
            for play in 0..plays {
                game.again(Luck::new(2, play));
                loop {
                    if game.rolled(k).is_some_and(|x| x > 0.0) {
                        game.act(Act::Save(k));
                    }
                    let s = game.state.slots[k];
                    let count = (s.phase < PHASES).then(|| s.xp / xp[s.phase - 1]);
                    let set = slot.bin[SETS.of(&s.saved)];
                    use crate::infusion::Action;
                    match solved.action(s.phase, count.unwrap_or(0) as usize, set) {
                        Action::Stop => break,
                        Action::Scroll(i) => game.act(Act::Scroll(k, i + 1)),
                        _ => game.act(Act::Infuse(k)),
                    }
                }
                let gain = 100.0 * (game.ln_cp(game.state.total) - c.total().cp(c.orb()).ln());
                let paid = game.paid(0);
                gold.push(paid.gold);
                score.push(paid.score(&[1.0; LUCKS]) - g * gain);
                worth.push(gain);
            }
            let (a, b) = (off(&gold, right.gold), off(&worth, right.worth));
            let both = off(&score, right.gold - g * right.worth);
            println!(
                "{}: gold {:.0} {a:.2?}, worth {:.3} {b:.3?}, both {both:.2?}",
                SLOTS[k], right.gold, right.worth
            );
            assert!(a.1.abs() < 4.0 && b.1.abs() < 4.0);
        }
    }

    /// an uncut astrogem by the solver's advice comes to what the solver says, and a reset takes it back to its start
    #[test]
    fn cuts_as_solved() {
        let (market, runs) = (Market::korea(), Runs::default());
        let c = account(5003.0).character;
        let of = |g: Gem| (g.pt as f64 + g.st[2] as f64 - g.req as f64 + 3.0).max(0.0);
        let worth = |i: usize| gem_at(1, i).map_or(0.0, of);
        let term: Vec<f64> = (0..10_000).map(worth).collect();
        for rarity in 0..3 {
            let mut cutter = Cutter::new(term.clone(), 1, rarity, [0, 2], 1.0 / 2e4);
            let owned = Owned {
                uncut: vec![Cutting::new(0, 1, rarity, [0, 2])],
                resets: 1,
                ..Owned::default()
            };
            let mut game = Game::new(&c, owned, &market, &runs, 100.0, Guess::Price(1e6));
            let (mut gold, mut got) = (vec![], vec![]);
            for play in 0..100_000 {
                game.again(Luck::new(3, play));
                game.act(Act::Look(0));
                let gem = |g: &Game| g.state.owned.uncut[0];
                while gem(&game).left > 0 {
                    match cutter.advice(&gem(&game)) {
                        0 => game.act(Act::Process(0)),
                        1 => game.act(Act::Reroll(0)),
                        _ => break,
                    }
                }
                let g = gem(&game).finished();
                let x = if gem(&game).begun() { of(g) } else { 0.0 };
                gold.push(game.state.gold);
                got.push(x - game.state.gold / 2e4);
                let c = gem(&game);
                if c.begun() && c.left > 0 {
                    let paid = game.state.gold;
                    game.act(Act::Reset(0));
                    let fresh = Cutting::new(0, 1, rarity, [0, 2]);
                    let now = gem(&game);
                    assert_eq!(
                        (now.levels, now.effects, now.left),
                        (fresh.levels, fresh.effects, fresh.left)
                    );
                    assert_eq!(
                        (now.rerolls, now.gold(), now.drawn),
                        (fresh.rerolls, 900.0, 4)
                    );
                    assert!(
                        now.resets == 0 && !game.legal(&Act::Reset(0)) && game.state.gold == paid
                    );
                }
            }
            let (a, b) = (off(&gold, cutter.gold), off(&got, cutter.value));
            println!(
                "rarity {rarity}: gold {:.0} {a:.2?}, value {:.4} {b:.4?}",
                cutter.gold, cutter.value
            );
            assert!(a.1.abs() < 4.0 && b.1.abs() < 4.0);
        }
    }

    /// controllers: three times an infusion, a quarter of its xp, the official odds, owned ones first and then a
    /// week's worth for crystals
    #[test]
    fn altered_by_the_rules() {
        let (market, runs) = (Market::korea(), Runs::default());
        let c = account(1602.0).character;
        let owned = Owned {
            controllers: [1, 0],
            ..Owned::default()
        };
        let mut game = Game::new(&c, owned, &market, &runs, 100.0, Guess::Price(1e6));
        let (n, k) = (20_000, 2);
        let (mut kinds, mut grades, mut rose) = ([0; 5], [0; 5], 0);
        for play in 0..n {
            game.again(Luck::new(4, play));
            assert!(!game.legal(&Act::Alter(k, 0, What::Kind)));
            game.act(Act::Infuse(k));
            let (gold, s) = (game.state.gold, game.state.slots[k]);
            game.act(Act::Alter(k, 1, What::Kind));
            let to = game.state.slots[k];
            assert_eq!(game.state.gold, gold);
            let (was, now) = (s.rolled.unwrap().lines, to.rolled.unwrap().lines);
            assert!(was[0] == now[0] && was[2] == now[2] && was[1].1 == now[1].1);
            match to.phase > s.phase {
                true => rose += 1,
                false => assert_eq!(to.xp, s.xp + 45),
            }
            kinds[now[1].0 as usize] += 1;
            game.act(Act::Alter(k, 1, What::Grade));
            let line = game.state.slots[k].rolled.unwrap().lines[1];
            assert!(line.0 == now[1].0);
            grades[line.1] += 1;
            let crystals = 35.0 * market.pheon / 8.5;
            assert!((game.state.gold - gold - crystals).abs() < 1e-6);
            game.act(Act::Alter(k, 0, What::Grade));
            assert!(!game.legal(&Act::Alter(k, 0, What::Grade)) && game.state.for_sale == [1, 3]);
            game.act(Act::Infuse(k));
            assert!(game.legal(&Act::Alter(k, 0, What::Grade)));
        }
        let near = |count: i32, p: f64| {
            let z = (count as f64 - n as f64 * p) / (n as f64 * p * (1.0 - p)).sqrt();
            assert!(z.abs() < 4.0, "{count} of {n}, not {p}");
        };
        (kinds.iter().zip([0.045, 0.07, 0.105, 0.18, 0.6])).for_each(|(c, p)| near(*c, p));
        (grades.iter().zip([0.32, 0.28, 0.24, 0.105, 0.055])).for_each(|(c, p)| near(*c, p));
        near(rose, 0.0065);
    }

    /// the planner's plays, done again act by act on the same luck
    #[test]
    fn the_planner_again() {
        let (korea, runs) = (Market::korea(), Runs::default());
        let a = account(5003.0);
        let c = infused(&a.character, &korea, 1e6, &mut StdRng::seed_from_u64(1));
        let stock = Stock(a.stocks[3].stock().0.map(|x| 0.5 * x));
        for free in [1.0, 0.3] {
            let (market, stock) = crate::groups::tests::in_lots(&korea, &stock, free);
            let sure = Sure::new(&c, &market, &stock, 4, 8.0).tabled(&c, &market, &stock, 4);
            let mut slots = crate::gate::slots(&c, &market, true);
            let with = (&sure, &runs, &market, &stock);
            let rule = Rule::new(&c, &mut slots, with);
            let owned = Owned {
                stock,
                ..Owned::default()
            };
            let mut game = Game::new(&c, owned, &market, &runs, 4.0, Guess::sure(&sure));
            for (k, within) in (0..32).map(|k| {
                (
                    k,
                    [Within::Never, Within::Streak, Within::Tap, Within::Groups][k as usize % 4],
                )
            }) {
                let again = (4 * (within != Within::Never) as usize, within);
                let mut luck = Luck::new(5, k);
                let first = crate::gate::play(&c, &rule, &mut slots, with, 4.0, again, &mut luck);
                let paid = play(&mut game, &mut Again(luck.done.iter()), Luck::new(5, k));
                assert!(paid.reached && paid.acts == luck.done.len());
                assert!((paid.gold / first.gold - 1.0).abs() < 1e-9);
            }
        }
        // things bought whole too, where skill gems are cheap enough to be bought
        let mut cheap = korea.clone();
        cheap.gems.iter_mut().for_each(|p| *p *= 0.2);
        cheap.whole.listed[8] = vec![(3.0, 0.9 * cheap.gems[8])];
        let mut seen = [false; 3];
        for (cp, infusing) in [(5003.0, 1e6), (3590.0, 0.0), (1602.0, 0.0)] {
            let a = account(cp);
            let rng = &mut StdRng::seed_from_u64(1);
            let c = infused(&a.character, &korea, infusing, rng);
            let (c, market, _) = things(&c).used(&c, &cheap);
            let sure = Sure::new(&c, &market, &stock, 4, 8.0).tabled(&c, &market, &stock, 4);
            let mut slots = crate::gate::slots(&c, &market, true);
            let with = (&sure, &runs, &market, &stock);
            let rule = Rule::new(&c, &mut slots, with);
            let owned = Owned {
                stock,
                ..Owned::default()
            };
            let mut game = Game::new(&c, owned, &market, &runs, 6.0, Guess::sure(&sure));
            for k in 0..8 {
                let within =
                    [Within::Never, Within::Streak, Within::Tap, Within::Groups][k as usize % 4];
                let again = (4 * (within != Within::Never) as usize, within);
                let mut luck = Luck::new(5, k);
                let first = crate::gate::play(&c, &rule, &mut slots, with, 6.0, again, &mut luck);
                let paid = play(&mut game, &mut Again(luck.done.iter()), Luck::new(5, k));
                assert!(paid.reached && paid.acts == luck.done.len());
                assert!(
                    (paid.gold / first.gold - 1.0).abs() < 1e-9,
                    "{cp} {k}: {} {}",
                    paid.gold,
                    first.gold
                );
                for act in &luck.done {
                    match act {
                        Act::Gems(_) => seen[0] = true,
                        Act::Book(_) => seen[1] = true,
                        Act::Scroll(..) => seen[2] = true,
                        _ => (),
                    }
                }
            }
        }
        assert!(seen.iter().all(|x| *x), "{seen:?}");
        let market = korea;
        // and what no policy gets to is said to have failed
        let mut far = Game::new(
            &c,
            Owned::default(),
            &market,
            &runs,
            500.0,
            Guess::Price(1e6),
        );
        assert!(!play(&mut far, &mut Cheapest, Luck::new(6, 0)).reached);
        let mut near = Game::new(&c, Owned::default(), &market, &runs, 0.5, Guess::Price(1e6));
        assert!(play(&mut near, &mut Greedy::default(), Luck::new(6, 0)).reached);
    }
}
