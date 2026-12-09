# Part 2 (2부) update

**INCOMPLETE: research as of 2026-12-09.** Many numbers the calculator needs are not yet public. Update this note (and its gaps list) after each of:

- **2026-12-16**: West Powerpass sales end; look for a West Part 2 date on playlostark.com.
- **2026-12-19**: LOA ON Winter (KINTEX), where growth systems not yet shown are to be explained.
- **~2026-12-23**: KR "신들의 전쟁" launch; the 2부 patch notes (업데이트 노트) should hold rates, costs and conversion ratios. Also read the in-game honing UI.
- **West launch** (unannounced; Maxroll's "Jan 20" is a guess): check whether West numbers match KR.
- **Summer 2027**: first honing cap expansion and Elgic 5.

When updating, mark each item as official (notice/patch notes) or stream/fan recap, and remove gaps that are filled.

## Timing

- KR: no official 2부 maintenance date. 신들의 전쟁 rolls out from 12/23 and Part 2 is very likely tied to it, but no source states that.
- West: official article (12/4) says the date will be announced later. Powerpass sales end 12/16.

## Honing (confirmed, official)

- Honing moves from gear to **slots**: swapping gear keeps the honing level. Honing raises slot power, not item level.
- **Advanced honing and special honing are removed.** Leapstones and shard XP are gone.
- Item level comes from **grade + polishing (연마)**: each grade is +25 item level, each polish +5, up to 5 polishes, 100% success (feed a duplicate item). Ancient polish 5 = 1825. Combat power (전투력), not item level, gates content and rewards.
- 16 slots. Honed (left side): Weapon, Vambraces, Helm, Pauldrons, Chest, Pants, Gloves, Belt (new). Right side (accessories, Relic 성물, Seal 인장) grows by Magick Infusion (마력 주입), not honing.
- Carry-over: each slot keeps its honing level and Artisan's Energy. Vambraces keep their own level. **Belt starts at +0.** No item level goes down (e.g. 1785–1790 → Ancient polish 0 at 1800; 1795–1800 → Ancient polish 3 at 1815).
- Esther → Sidereal weapon: evolution and conversion removed; from Elgic 4 it grows by polishing, which also raises the weapon slot's honing level. Evolution 9/10 + Elgic 3 → honing +25. An Esther weapon ≥1800 grants the weapon-derived pieces as if from a +25 weapon.
- Materials:
  - T3 materials removed; Honor Shards → Silver.
  - Fusion, Destruction/Guardian stones, Breaths → new Part 2 materials at an undisclosed ratio, "same performance".
  - Leapstones, Destiny Shards, Metallurgy/Tailoring, special honing materials, quality materials, Karma, bracelet reroll tickets → Part 2 exchange tokens. Extra tokens per slot from the highest-quality piece.
  - Quality is removed.

## Honing (stream and fan recaps, not official text)

- Pity: +1% per failure from the first failure (now 0.5% rising to 1% over 10).
- Odds curve: about 3% between steps at +21 and above, about 2% at +15 and below.
- Must reach +25 to start the next tier (a gate; no cap stated).
- Cap not raised at launch; first expansion summer 2027, then yearly (left side each summer, right side each winter). After an expansion odds start hard and ease later. Lower tiers get easier, possibly via next-tier materials raising odds (under consideration).
- Token rates set from market prices over the weeks before the change; tokens keep the old binding; a bound → roster-bound route for grown characters.
- Kakao.gg: intent to keep the cost of equal growth similar for at least a year (not market prices).
- One UI example (Loseii only): Helmet +11→+12, 5.00% success, Artisan's 6.97%, 118 + 7 of two materials, 22,567 silver, 1,565 gold per tap, optional "위대한 바늘" ×20 per tap, one- and three-tap buttons.

## Gaps

1. No success rate table (base rate per level; whether Artisan's still fills at about 46.5% of the rate; full-pity rule).
2. No cost per tap (materials, silver, gold); whether special slots cost more and by how much.
3. New material names and count; whether weapon and armor still use separate stones.
4. Conversion ratios (stones, Fusion, Breath → new materials) and token amounts; the market-price formula.
5. Token shop contents, prices, limits.
6. Whether Breaths still add success chance and how much; whether books are gone; what "위대한 바늘" is.
7. What +25 and a "tier" of slot honing mean past the gate.
8. Lower-tier easing method (undecided).
9. Vambraces honed above the weapon (open).
10. Item level / combat power per honing level per slot.
11. Suspect table cells: Esther evolution 7 / Elgic 3 lists 1785 (Jan 2026 patch notes say 1745); KR notice rows for Ancient polish 1 and Relic polish 0/1 were unreadable in extraction; the 12/8 revision deleted a "mis-stated" armor item level line.
12. Whether the West matches KR.
13. Binding and tradability of new materials. Auction House listings are cancelled at the update; sources disagree on whether its removal is permanent (official West, Maxroll) or temporary (Gametoc, Loseii).

## Effect on the calculator

The current model (advanced and special honing, leapstone/shard costs, pity ramping over 10 failures) is obsolete for KR from about 12/23. Slot state carries over cleanly (honing level + Artisan's per slot, Belt new at +0). Polishing is deterministic: a cost lookup, not a simulation. If taps remain "base rate + per-failure bonus + Artisan's", the normal honing core likely survives with new tables (inference).

## Sources

- Official KR notice 13608 (11/25, revised 11/27, 12/7, 12/8): https://m-lostark.game.onstove.com/News/Notice/Views/13608
- Official West article (12/4): https://www.playlostark.com/en-gb/news/articles/part-2-changes-gear-growth-systems
- Maxroll (12/4): https://maxroll.gg/lost-ark/news/list-of-major-overhauls-for-lost-ark-part-2-update
- Loseii On-Air recap (11/20): https://www.loseii.com/loa-part-2-rework/
- Inven On-Air summary (11/20): https://www.inven.co.kr/board/webzine/6271/4325564
- Gametoc (11/20): https://www.gametoc.co.kr/news/articleView.html?idxno=113277 ; (12/3, 12/23 date): https://www.gametoc.co.kr/news/articleView.html?idxno=113691
- Kakao.gg (11/7): https://www.kakao.gg/games/lostark/%EB%A1%9C%EC%8A%A4%ED%8A%B8%EC%95%84%ED%81%AC-8%EC%A3%BC%EB%85%84-2%EB%B6%80-%EA%B0%9C%ED%8E%B8-%EC%A0%95%EB%A6%AC-%EC%84%B1%EC%9E%A5-%EC%9D%B4%EA%B4%80%EB%B3%B4%EB%8B%A4-%EC%A4%91%EC%9A%94%ED%95%9C-%EC%84%B1%EC%9E%A5%EC%9D%98-%EC%9D%B4%EC%9C%A0
