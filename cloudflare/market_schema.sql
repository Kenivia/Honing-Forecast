-- D1 hf-market (binding MARKET): market data from the scanner (by the relay, worker.js Scans) and the 5-minute collector (collect.js).
-- Price series records are binary (cloudflare/series.js).

-- every item key ever seen ("material/<slug>", "gem/lv-<level>-<type>", "exchange/crystal"), for short ids in blobs
CREATE TABLE IF NOT EXISTS items (
  id INTEGER PRIMARY KEY,
  key TEXT UNIQUE
);

-- records arriving on a UTC day, per job ("scan" or a collector job) and region: [item id, length, ...record] each,
-- moved into series by the rollup job once the day is over
CREATE TABLE IF NOT EXISTS today (
  job TEXT,
  region TEXT,
  day TEXT,
  body BLOB,
  PRIMARY KEY (job, region, day)
);

-- an item's records in one region and UTC month; packed (gzip, sorted, deduped) by the close job about 15 days after
-- the month ends, records for a packed month are dropped. updated: ms of the last write, for incremental pulls
CREATE TABLE IF NOT EXISTS series (
  region TEXT,
  item INTEGER,
  month TEXT,
  packed INTEGER,
  updated INTEGER,
  body BLOB,
  PRIMARY KEY (region, item, month)
);

-- newest reads per region: "prices" {slug: [price, at]} (at: the pass started or collector hour), "gems" the newest
-- pass's gem searches, "exchange" the newest currency exchange read
CREATE TABLE IF NOT EXISTS latest (
  region TEXT,
  kind TEXT,
  at TEXT,
  body TEXT,
  PRIMARY KEY (region, kind)
);

-- scanner passes taken in the last 30 days, so one sent twice counts once (the relay keeps them whole; body is only in
-- rows from before 2026-12-14, pulled by scripts/pull-scans.mjs); ids continue from
-- hf-analytics market_scans' (sqlite_sequence set to 10000 when made)
CREATE TABLE IF NOT EXISTS passes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  region TEXT,
  started TEXT,
  finished TEXT,
  received INTEGER,
  body TEXT,
  UNIQUE (region, started)
);

INSERT INTO sqlite_sequence (name, seq) SELECT 'passes', 10000 WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'passes');

-- Mari's Secret Shop, one row per 12 h period (UTC start; the same in every region): [{name, crystals, contents}]
-- (contents as the shop products'; rows before 2026-12-08 are the GUI's [{name, quantity, crystals}], left out of GET /mari)
CREATE TABLE IF NOT EXISTS mari (
  start TEXT PRIMARY KEY,
  body TEXT
);

-- the Lost Ark Shop's products, a row each time they changed (the same in every region): [{...product}]
CREATE TABLE IF NOT EXISTS shop (
  at TEXT PRIMARY KEY,
  region TEXT,
  body TEXT
);

-- lostark.bible /stats/generic, one row per day it was made: {key: count} (collect.js, parseBible)
CREATE TABLE IF NOT EXISTS stats (
  day TEXT PRIMARY KEY,
  body TEXT
);

-- what the ids in a source's keys are: {id: {...}}
CREATE TABLE IF NOT EXISTS catalog (
  source TEXT PRIMARY KEY,
  body TEXT
);

-- each job's progress: the slot (UTC hour or day) being worked, its units left, the last slot done
CREATE TABLE IF NOT EXISTS jobs (
  name TEXT PRIMARY KEY,
  slot TEXT,
  units TEXT,
  done TEXT,
  failing_since INTEGER,
  alerted INTEGER,
  error TEXT
);

-- small state: "run" {started, finished, unfinished, alerted}
CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  body TEXT
);
