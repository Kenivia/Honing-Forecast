// Replies (CORS, Workers Cache), the per-minute limit on upstream fetches, and the headers lostark.bible is fetched with.

// seconds Workers Cache keeps a 200 unless the route says otherwise; a hit never runs the Worker
export const CACHE_S = 60;
// upstream fetches per minute, across all of Cloudflare; the Korean API allows 100, the collector takes up to 40 a run
const LIMITS = { market: 10, bible: 200, kr: 40, ru: 60 };

export const UWUOWO_HEADERS = {
  "User-Agent":
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
  Accept: "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
  "Accept-Language": "en-US,en;q=0.9",
  "Accept-Encoding": "gzip, deflate, br",
  Connection: "keep-alive",
  Referer: "https://honing-forecast.com/",
};

// One fetch from the source, unless this minute's are used up. Only cache misses get here.
export async function allow(env, source) {
  const row = await env.DB.prepare(
    `INSERT INTO limits (source, minute, n) VALUES (?1, ?2, 1)
     ON CONFLICT (source) DO UPDATE SET n = CASE WHEN minute = ?2 THEN n + 1 ELSE 1 END, minute = ?2
     WHERE minute != ?2 OR n < ?3
     RETURNING n`,
  )
    .bind(source, Math.floor(Date.now() / 60_000), LIMITS[source])
    .first();
  return row !== null;
}

// cache: seconds Workers Cache keeps the response, 0 for none; errors are never cached
export function reply(body, status, type = "text/plain", cache = status === 200 ? CACHE_S : 0) {
  return corsResponse(
    new Response(body, {
      status,
      headers: {
        "Content-Type": type,
        "Cache-Control": cache ? `public, max-age=${cache}` : "no-store",
      },
    }),
  );
}

export function corsResponse(response, status) {
  if (response === null) {
    return new Response(null, {
      status: status ?? 204,
      headers: corsHeaders(),
    });
  }
  const headers = new Headers(response.headers);
  for (const [k, v] of Object.entries(corsHeaders())) {
    headers.set(k, v);
  }
  return new Response(response.body, {
    status: response.status,
    statusText: response.statusText,
    headers,
  });
}

function corsHeaders() {
  return {
    "Access-Control-Allow-Origin": "*",
    "Access-Control-Allow-Methods": "GET, POST, PUT, DELETE, OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type, Authorization, X-Save-Meta",
  };
}
