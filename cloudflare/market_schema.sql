-- D1 hf-market (binding MARKET): what the 5-minute cron collects (collect.js)

-- per source, region, group and UTC day: {key: [24 hourly values, null where none]}
CREATE TABLE IF NOT EXISTS hourly (
  source TEXT,
  region TEXT,
  grp TEXT,
  day TEXT,
  body TEXT,
  PRIMARY KEY (source, region, grp, day)
);

-- per source, region, group and month: {key: [31 daily values, null where none]}
CREATE TABLE IF NOT EXISTS daily (
  source TEXT,
  region TEXT,
  grp TEXT,
  month TEXT,
  body TEXT,
  PRIMARY KEY (source, region, grp, month)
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
