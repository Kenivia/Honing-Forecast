// Who the Worker's /user routes let in (cloudflare/users.js), on an in-memory SQLite with the real schema.
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import fs from "node:fs";
import { handleUser } from "../../../cloudflare/users.js";

const { DatabaseSync } = process.getBuiltinModule("node:sqlite");
const { webcrypto } = process.getBuiltinModule("node:crypto");
const DAY = 86_400_000;

function d1() {
  const db = new DatabaseSync(":memory:");
  db.exec(fs.readFileSync("cloudflare/users_schema.sql", "utf8"));
  const prepare = (sql: string) => {
    let args: any[] = [];
    const s = {
      bind: (...a: any[]) => ((args = a), s),
      first: async () => db.prepare(sql).get(...args) ?? null,
      all: async () => ({ results: db.prepare(sql).all(...args) }),
      run: async () => db.prepare(sql).run(...args),
    };
    return s;
  };
  return {
    prepare,
    batch: (list: any[]) => Promise.all(list.map((s) => s.run())),
  };
}

let env: any;
let bible: ReturnType<typeof vi.fn>;
let user_status: number;
beforeEach(() => {
  env = { USERS: d1(), BIBLE_CLIENT_ID: "ours" };
  user_status = 200;
  // every token is valid on lostark.bible and belongs to user 7, whichever app it was issued to
  bible = vi.fn(async (url: string, init: any) => {
    if (url.endsWith("/oauth/token"))
      return init.body.get("code") === "good" &&
        init.body.get("client_id") === "ours"
        ? Response.json({
            access_token: "uwo_ours",
            token_type: "Bearer",
            expires_in: 7776000,
          })
        : Response.json({ error: "invalid_grant" }, { status: 400 });
    return Response.json({ id: 7 }, { status: user_status });
  });
  vi.stubGlobal("fetch", bible);
  // jsdom's has no subtle
  vi.stubGlobal("crypto", webcrypto);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

const call = (method: string, path: string, token?: string, body?: string) =>
  handleUser(
    new Request(`https://api${path}`, {
      method,
      body,
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    }),
    env,
    path,
  );
const sign_in = (code = "good") =>
  call(
    "POST",
    "/user/session",
    undefined,
    JSON.stringify({
      code,
      verifier: "v",
      redirect_uri: "https://site/auth/callback",
    }),
  );
const status = async (token?: string) =>
  (await call("GET", "/user/saves", token)).status;

it("refuses another app's token, for every route, without asking lostark.bible", async () => {
  expect(await status("uwo_theirs")).toBe(401);
  expect((await call("DELETE", "/user/saves", "uwo_theirs")).status).toBe(401);
  expect((await call("PUT", "/user/account", "uwo_theirs", "off")).status).toBe(
    401,
  );
  expect((await call("GET", "/user/overwritten", "uwo_theirs")).status).toBe(
    401,
  );
  expect(await status()).toBe(401);
  expect(bible).not.toHaveBeenCalled();
  // also once the same user has signed in here
  await sign_in();
  expect(await status("uwo_theirs")).toBe(401);
});

it("accepts the token it exchanged, until sign-out", async () => {
  const response = await sign_in();
  expect((await response.json()).access_token).toBe("uwo_ours");
  expect(response.headers.get("Cache-Control")).toBe("no-store");
  expect(Object.fromEntries(bible.mock.calls[0][1].body)).toEqual({
    grant_type: "authorization_code",
    client_id: "ours",
    code: "good",
    code_verifier: "v",
    redirect_uri: "https://site/auth/callback",
  });
  expect(await status("uwo_ours")).toBe(200);
  await call("DELETE", "/user/session", "uwo_ours");
  expect(await status("uwo_ours")).toBe(401);
});

it("a code lostark.bible refuses signs nobody in", async () => {
  expect((await sign_in("bad")).status).toBe(502);
  expect(await env.USERS.prepare("SELECT * FROM tokens").first()).toBeNull();
});

it("asks lostark.bible again after a day, and drops a revoked token", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  await sign_in();
  bible.mockClear();
  expect(await status("uwo_ours")).toBe(200);
  expect(bible).toHaveBeenCalledTimes(0);
  vi.setSystemTime(Date.now() + DAY + 1);
  expect(await status("uwo_ours")).toBe(200);
  expect(await status("uwo_ours")).toBe(200);
  expect(bible).toHaveBeenCalledTimes(1);

  // lostark.bible being down does not sign anyone out
  vi.setSystemTime(Date.now() + DAY + 1);
  user_status = 503;
  expect(await status("uwo_ours")).toBe(502);
  user_status = 401;
  expect(await status("uwo_ours")).toBe(401);
  user_status = 200;
  expect(await status("uwo_ours")).toBe(401);
});
