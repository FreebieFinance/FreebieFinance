// JSON over HTTP with a timeout and a few retries, for public APIs that occasionally time out or rate-limit.
// Retries network errors, timeouts, 429 and 5xx, waiting a little longer each time. Any other status fails at once.

export type GetJsonOptions = { tries?: number; waitMs?: number; timeoutMs?: number; fetchFn?: typeof fetch };

export async function getJson<T>(url: string, init: RequestInit = {}, opts: GetJsonOptions = {}): Promise<T> {
  const { tries = 3, waitMs = 1000, timeoutMs = 15_000, fetchFn = fetch } = opts;
  let last: unknown;
  for (let attempt = 1; attempt <= tries; attempt++) {
    const r = await fetchFn(url, { ...init, signal: AbortSignal.timeout(timeoutMs) }).catch((e: unknown) => { last = e; return null; });
    if (r?.ok) return (await r.json()) as T;
    if (r) {
      last = new Error(`${new URL(url).host}: HTTP ${r.status}`);
      if (r.status !== 429 && r.status < 500) break;
    }
    if (attempt < tries) await new Promise((done) => setTimeout(done, waitMs * attempt));
  }
  throw last instanceof Error ? last : new Error(String(last));
}
