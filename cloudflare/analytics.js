import { reply } from "./http.js";
import { BIBLE_REGIONS, lookUp, valid_name } from "./character.js";

// Analytics into D1 hf-analytics: roster snapshot uploads with their characters' raids and gear, a follow-up lookup a
// day after each export, and the domain move's reports.

const MAX_UPLOAD = 300_000;
// one upload's share of the lostark.bible limit
const MAX_CHARS = 40;
// an exported character is looked up again this long after its last export
const FOLLOWUP_MS = 24 * 3600 * 1000;

// one row per domain-move outcome a browser reports
export async function handleMove(request, env) {
  const body = await request.text();
  if (body.length > 2000) return reply("Too large", 413);
  const { site, version, outcome, error, chunks, bytes } = JSON.parse(body);
  if (typeof outcome !== "string") return reply("Bad report", 400);
  const text = (v) => (typeof v === "string" ? v.slice(0, 300) : null);
  const int = (v) => (Number.isInteger(v) ? v : null);
  await env.DB.prepare(
    `INSERT INTO moves (received, site, version, outcome, error, chunks, bytes) VALUES (?, ?, ?, ?, ?, ?, ?)`,
  )
    .bind(
      Date.now(),
      text(site),
      text(version),
      text(outcome),
      text(error),
      int(chunks),
      int(bytes),
    )
    .run();
  return reply("ok", 200, "text/plain", 0);
}

// One roster's snapshots, stored with each character's recent raids from lostark.bible and
// without anything that names the character.
export async function handleSnapshots(request, env, ctx) {
  const body = await request.text();
  if (body.length > MAX_UPLOAD) {
    return reply("Too large", 413);
  }
  const { roster, region, version, snapshots } = JSON.parse(body);
  if (typeof roster !== "string" || !Array.isArray(snapshots)) {
    return reply("Bad upload", 400);
  }

  // the latest name of each character
  const names = {};
  for (const snapshot of snapshots) {
    for (const [id, char] of Object.entries(snapshot.chars ?? {})) {
      names[id] = char.name;
      delete char.name;
    }
  }
  const { raids, gear } = await lookUp(
    ctx,
    region,
    Object.fromEntries(Object.entries(names).slice(0, MAX_CHARS)),
  );
  const writes = [
    insertUpload(env, roster, region, version, snapshots, raids, gear),
  ];

  // the exported characters' follow-ups, pushed back by every export
  for (const id of new Set(snapshots.map((snapshot) => snapshot.by))) {
    if (!BIBLE_REGIONS[region] || !valid_name(names[id])) continue;
    writes.push(
      env.DB.prepare(
        `INSERT INTO pending (char, roster, region, version, name, due) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (char) DO UPDATE SET roster = ?2, region = ?3, version = ?4, name = ?5, due = ?6`,
      ).bind(
        id,
        roster,
        region,
        String(version),
        names[id],
        Date.now() + FOLLOWUP_MS,
      ),
    );
  }
  await env.DB.batch(writes);
  return reply("ok", 200, "text/plain", 0);
}

const insertUpload = (env, roster, region, version, snapshots, raids, gear) =>
  env.DB.prepare(
    "INSERT INTO uploads (received, roster, region, version, snapshots, raids, gear) VALUES (?, ?, ?, ?, ?, ?, ?)",
  ).bind(
    Date.now(),
    roster,
    String(region),
    String(version),
    JSON.stringify(snapshots),
    JSON.stringify(raids),
    JSON.stringify(gear),
  );

// The characters whose follow-up is due, looked up again and stored as an upload without
// snapshots, one per roster. A rate-limited one stays for the next run.
export async function followUp(env, ctx) {
  const { results } = await env.DB.prepare(
    "SELECT * FROM pending WHERE due <= ? ORDER BY due LIMIT ?",
  )
    .bind(Date.now(), MAX_CHARS)
    .all();
  const rosters = Object.groupBy(results, (row) => row.roster);
  for (const rows of Object.values(rosters)) {
    const { roster, region, version } = rows[0];
    const found = await lookUp(
      ctx,
      region,
      Object.fromEntries(rows.map((row) => [row.char, row.name])),
    );
    const done = rows.filter((row) => found.gear[row.char] !== "rate limited");
    if (done.length === 0) continue;
    const pick = (by) =>
      Object.fromEntries(done.map((row) => [row.char, by[row.char]]));
    await env.DB.batch([
      insertUpload(
        env,
        roster,
        region,
        `followup ${version}`,
        [],
        pick(found.raids),
        pick(found.gear),
      ),
      // unless an export pushed it back meanwhile
      ...done.map((row) =>
        env.DB.prepare("DELETE FROM pending WHERE char = ? AND due = ?").bind(
          row.char,
          row.due,
        ),
      ),
    ]);
  }
}
