# Scanner config and calibration

Where the scanner's templates and brightness constants come from. All developer tooling; users calibrate nothing.

## ScannerConfig.msgpack

`public/ScannerConfig.msgpack` is a list of templates: raw RGBA (`data`, a msgpack bin), name, tag, offset rectangle and an optional required confidence that overrides the default limit. The frontend fetches it, like the OCR model, on the first visit to the scanner page. A build ships both brotli-compressed (`brotli_files` in `vite.config.ts`, decompressed by `load_file`); `public/` keeps them raw for the Rust and Python tools. A `text/html` response counts as a failed download (a missing file comes back as `index.html`).

Tags (matched literally):

- **Icon:** one per material or chest art, matched against slots.
- **Decoy:** a look-alike we do not count, `~<icon>@<rarity>` (`Pipeline.md`, "Slots").
- **Anchor:** fixed UI and page tabs, offsets at 1440p. A tab's offset is from its window's origin; an anchor's is from the root it gives (the window origin, or the UI block's top left for the Storage button). Sizes divisible by 4 scale cleanly to 1080p; a text template that is not loses several points of score.

**Template names are a contract** with the Rust constants (`anchor_defs.rs` looks them up by string; "Char Inventory Anchor 1" is the lone inventory's sort button): a missing name panics.

## How it is produced

1. **Icons and decoys:** `scanner_setup/templates/make_msg_pack.py` composites art over its rarity background and replaces those templates, leaving the rest. Its inputs:
   - `items.json`: a row per in-game item: tooltip `title`, `icon` (a file in `templates/Icons`), `rarity`. Rows may share an icon; a row without one is only a title the tooltip reader accepts. An optional `confidence` must be the same on every row of an icon (the books have it, their slots score a little lower). A book row's `body` is its gear and levels as the tooltip describes them.
   - `chests.json` with `ChestIcons/` (each "top" row is a template `<icon>@<rarity>`), and `decoys.json` with `DecoyIcons/`, both generated (`Game/Generated data.md`).
2. **Anchors:** `scanner_setup/anchor setup/anchors.py` edits them in place:
   - `add <still> <name> <x> <y> <w> <h> --offset <x> <y> [--brightness 70] [--confidence 0.8]` cuts a whole-pixel rectangle out of a 1440p still, normalises it from the still's setting, and adds or replaces the anchor.
   - `locate <still> <name>` finds a stored anchor and says how far the pixels are apart, which gives the rectangle to cut again and checks the still's setting.
   - `list`, `confidence <name> <value|none>`, `remove <name>`, `export` (every anchor as PNG in `anchor setup/anchors/`).

Adding an item: art in `templates/Icons`, a row in `items.json`, for a material `chests.py` and `decoys.py`, `make_msg_pack.py`, then `pnpm run wasm` (the tables are compiled in). The icon's file name is the template name the app sees. The TypeScript copies of scanner structs (`LoadStorage.ts`) are hand-written and unchecked.

Adding an anchor: its entry in `anchor_defs.rs` and a brightness curve. A bound must be at least the template's size; slack beyond is free. UI greyed or recoloured in another context needs its own template.

## Where the anchor templates were cut from

- Older ones: `scanner_setup/test_stills/resolutions/1440p`, normalised from setting **70** (read off the sort button's flat face, level 62 in all of them; the stills carry no record).
  - `storage page 1-4.png` (pet menu): storage tabs, pet Storage button, storage icon groups. `storage npc.png`: NPC Storage button. `inventory top left.png`: sort and search buttons, character tabs 1 active / 2 inactive. `pet icon.png`: the other two tab states.
  - No still has roster page 2 open, so its tabs are character-storage pixels, which look the same.
- Currency templates: `test_stills/currency 1440p/*.png`, setting **50**; window anchors and shard from `currency breakdown default position .png`, coins and bar icons from `char inventory no hover.png`, the gold tooltip title from `hovered in inventory tooltip left.png`. Coins are cut with rim and 2 px around. None has a curve. The game's files only hold the large currency art.

## Brightness

The game's brightness slider changes every pixel. The setting is estimated from the mean of matched anchors through a fitted curve per variant (`anchor_defs.rs`), and each crop is remapped to a reference setting before comparing. The model is in `How the game draws.md`; the gamma ratio and greyscale weights of a fit must match the Rust side.

- Curves of the sort, search and NPC Storage buttons are fitted over all 21 settings on both sweeps in `test_stills/brightness sweep`. To fit a new one, temporarily print the matched patch's mean in the anchor search over both sweeps. A variant may have no curve (the icon groups): it says nothing about brightness. The pet Storage button keeps a model-derived curve for lack of captures.
- **Calibrate at the resolution that matters:** a curve fitted at 1080p reads 2 to 3 settings high at 1440p.

## Art and backgrounds

Older `templates/Icons` are lossy copies from lostarkcodex.com; new ones are cut lossless from the game's sheets. `templates/Backgrounds/<rarity>.webp` is what shows behind a slot's art; the ancient one was rebuilt from recordings.

## Don't try

**Templates and calibration**
- Don't capture anchors from a live share: it stores screen positions, so offsets need hand editing. Cut them from stills.
- Don't trust a stored background without checking it against recordings: the ancient one was 20 to 38 levels too dark, so everything ancient scored 0.93 to 0.95. The fix: fit a cubic in x, y per channel to the median of the pixels the art leaves bare, over 20 normalised slots (`slot_scores --dump`). Refitting the other rarities only moved them by the fit's own error (3 to 8 levels).
- Don't calibrate a curve from the brightness model alone: up to 9 settings off.

**Icon matching** (bench of seven lossless 1080p captures, hard cases few)
- Don't match by score alone: highest non-template slot 0.966 against lowest true match 0.946 (chest trims, same art on another rarity, small art on a shared background). With decoys it is 0.924, and the 0.935 limit gets every slot right: the result to beat.
- Don't look for a better score: 24 were tried, the best got 1 to 3 slots wrong against 5, and worse on other captures. Weighting by art alone throws away the rarity.
- Don't soften or rescale the template: softening halves a true match's error but helps look-alikes as much.
- Don't lower the decoy threshold below 0.93: the gap grows but 0.93 (757 decoys) suffices against 6,530 at 0.90.
- Don't trust end records' labels for hard slots; corrections are in `LABELS` of `scanner_setup/scanner/icon_data.py`.
