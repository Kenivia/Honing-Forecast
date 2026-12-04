# Domain knowledge: don't try these

Warnings behind `../Domain knowledge.md`. Only read this when researching patches, income history or honing costs.

- **Don't look for a cause of the July 2025 stone "jump"** (EUC destruction 26 → 220 on 2025-07-23): it is the sale unit going from 10 to 100 stones, already fixed in D1. No binding was announced before it (KR LOA ON Summer 2025-06-21 and KR's 6/25 notes have none; the binding is KR 2025-12-10), and the two weeks before show no run-up.
- **Don't apply the 2025-04-23 advanced honing cut to the constants JSONs**: they already include it. Only the 2025-12-17 cut applies (`timeline.py`), and with it the JSON equals the wiki's current table.
- **Don't trust the official notes alone for honing changes**: check against Maxroll or the wiki's patch history; the notes are sometimes wrong.
- **Don't take Fate Embers as the only tradable stone source**: Sevek Atun gives more since 2026-02-04.
- **Don't search more sites for Chaos Gate gold or Sevek Atun before the binding** (searched 2026-12-04 in English and Korean): Inven, Maxroll and the KR notices give no numbers; namu.wiki and arca.live answer 403 and Fandom 402 to fetches (use the Fandom `api.php` route, `Community.md`). The saved KR pages in `research/income/patch notes/korean/` gave one fact: KR 1730 Chaos Gate bound gold 3,000 → 3,500 on 2026-01-07.
- **Don't date ban waves from steamcharts**: its data is monthly before the last month.
