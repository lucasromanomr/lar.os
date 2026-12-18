// Mock of app access: Ana (user 2) may use Movie Night; everyone else nothing.
import { json, type MockRoute } from "./respond";

let grants = new Map<number, string[]>([[2, ["movie-night"]]]);

/** Test seam: back to the starting grants. */
export function resetAppAccessMock(): void {
  grants = new Map([[2, ["movie-night"]]]);
}

export const appAccessMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/app-access/groups" && method === "GET") return json(200, []);
  const match = /^\/api\/v1\/app-access\/users\/(\d+)$/.exec(url.pathname);
  if (!match) return undefined;
  const id = Number(match[1]);
  if (method === "PUT") grants.set(id, [...new Set((body as { apps: string[] }).apps)].sort());
  return json(200, { apps: grants.get(id) ?? [] });
};
