-- D1 hf-users: cloud saves of lostark.bible users (users.js). Apply with
-- `wrangler d1 execute hf-users --remote --file users_schema.sql` (IF NOT EXISTS, safe to rerun).

-- lostark.bible tokens issued to this site (users.js, signIn), by SHA-256 of the token; checked again after a day
CREATE TABLE IF NOT EXISTS tokens (
  hash TEXT PRIMARY KEY,
  user_id INTEGER,
  checked_at INTEGER
);

-- the next device number per user, so a deleted device's number is never reused
CREATE TABLE IF NOT EXISTS users (
  user_id INTEGER PRIMARY KEY,
  next_n INTEGER
);

-- users who turned syncing off for the whole account: no device may upload
CREATE TABLE IF NOT EXISTS accounts_off (
  user_id INTEGER PRIMARY KEY
);

-- one save per device: the gzipped save JSON, its format version, its per-device counters
-- (JSON {device: uploads}) and summary (JSON {rosters, chars}); saved_at is the Worker's clock
CREATE TABLE IF NOT EXISTS saves (
  user_id INTEGER,
  device TEXT,
  n INTEGER,
  version INTEGER,
  counters TEXT,
  summary TEXT,
  saved_at INTEGER,
  body BLOB,
  PRIMARY KEY (user_id, device)
);

-- saves a conflict discarded (from_device's, for by_device's), or a restore replaced (restore = 1, by_device the
-- device whose overwritten save was restored); the newest 6 per user are kept
CREATE TABLE IF NOT EXISTS overwritten (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id INTEGER,
  at INTEGER,
  from_device TEXT,
  from_n INTEGER,
  by_device TEXT,
  by_n INTEGER,
  restore INTEGER,
  version INTEGER,
  summary TEXT,
  body BLOB
);
CREATE INDEX IF NOT EXISTS overwritten_user ON overwritten (user_id, id);
