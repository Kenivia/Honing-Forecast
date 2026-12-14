// Locks a machine to the network provider and country it connects from (the relay refuses its token from anywhere else),
// and shows every machine's. A machine without a lock is let in from anywhere, so a fresh install can connect first.
//   pnpm relay-lock                           every machine's lock and where it was last let in from
//   pnpm relay-lock <machine> here            to where it was last let in from
//   pnpm relay-lock <machine> <asn> <country> e.g. 9299 PH
//   pnpm relay-lock <machine> off
import fs from "node:fs";

const { url, token } = JSON.parse(fs.readFileSync("ignored/market/relay_admin.json", "utf8"));
// the zone's WAF refuses requests without a browser-like or named user agent
const headers = { authorization: `Bearer ${token}`, "user-agent": "hf-relay-lock" };
const [machine, asn, country] = process.argv.slice(2);
if (asn) {
  const to = asn === "off" ? null : asn === "here" ? { here: true } : { asn: Number(asn), country };
  const r = await fetch(`${url}/lock/${machine}`, { method: "PUT", headers, body: JSON.stringify(to) });
  console.log(r.status, await r.text());
}
for (const m of await (await fetch(`${url}/machines`, { headers })).json()) {
  console.log(`${m.machine}: lock ${JSON.stringify(m.lock)}, last from ${JSON.stringify(m.from)}`);
}
