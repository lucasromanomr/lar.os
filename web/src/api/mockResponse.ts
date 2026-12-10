// Response helpers shared by the `VITE_MOCK=1` fake backends.

export function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}

export function empty(status: number): Response {
  return new Response(null, { status });
}

export function apiError(status: number, code: string, error: string): Response {
  return json(status, { error, code });
}
