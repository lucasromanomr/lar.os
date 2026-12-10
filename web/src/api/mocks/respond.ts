// Shared helpers of the per-feature mock backends (`VITE_MOCK=1`).

/** A feature's mock: answers the requests it knows, `undefined` for the rest. */
export type MockRoute = (method: string, url: URL, body: unknown) => Response | undefined;

/** JSON response with the given status. */
export function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}

/** Empty 204 response. */
export function noContent(): Response {
  return new Response(null, { status: 204 });
}

/** The `{ error, code }` body the server sends on failures. */
export function failure(status: number, code: string, error: string): Response {
  return json(status, { error, code });
}
