// `VITE_MOCK=1` stand-in for `/api/v1/links`, kept in memory for the page's lifetime.
import type { LinkDto } from "./generated/LinkDto";
import type { LinkInputDto } from "./generated/LinkInputDto";

let links: LinkDto[] = [
  { id: 1, title: "Router", url: "http://192.168.1.1", createdAt: "2026-12-01T12:00:00Z" },
  { id: 2, title: "Home Assistant", url: "http://homeassistant.local:8123", createdAt: "2026-12-02T12:00:00Z" },
];
let nextId = 3;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

/** Answers a links request; the mock does not re-check titles and addresses like the server. */
export function mockLinks(method: string, path: string, body: unknown): Response {
  const id = Number(path.split("/")[4]);
  const input = body as LinkInputDto;
  if (method === "GET") return json(200, links);
  if (method === "POST") {
    const link = { id: nextId++, title: input.title.trim(), url: input.url.trim(), createdAt: new Date().toISOString() };
    links = [...links, link];
    return json(201, link);
  }
  const found = links.find((l) => l.id === id);
  if (!found) return json(404, { error: "link not found", code: "not_found" });
  if (method === "DELETE") {
    links = links.filter((l) => l.id !== id);
    return new Response(null, { status: 204 });
  }
  const updated = { ...found, title: input.title.trim(), url: input.url.trim() };
  links = links.map((l) => (l.id === id ? updated : l));
  return json(200, updated);
}
