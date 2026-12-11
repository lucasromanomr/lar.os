// `VITE_MOCK=1` stand-in for `/api/v1/links`, kept in memory for the page's lifetime.
import type { LinkDto } from "./generated/LinkDto";
import type { LinkInputDto } from "./generated/LinkInputDto";

let links: LinkDto[] = [
  { id: 1, title: "Router", url: "http://192.168.1.1", icon: "favicon", iconUrl: null, createdAt: "2026-12-01T12:00:00Z" },
  { id: 2, title: "Home Assistant", url: "http://192.168.8.181:8123", icon: "favicon", iconUrl: null, createdAt: "2026-12-02T12:00:00Z" },
];
let nextId = 3;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

const fields = (input: LinkInputDto) => ({
  title: input.title.trim(),
  url: input.url.trim(),
  icon: input.icon ?? "favicon",
  iconUrl: input.icon === "image" ? (input.iconUrl ?? null) : null,
});

/** Answers a links request; the mock does not re-check titles and addresses like the server. */
export function mockLinks(method: string, path: string, body: unknown): Response {
  const id = Number(path.split("/")[4]);
  const input = body as LinkInputDto;
  if (method === "GET") return json(200, links);
  if (method === "POST") {
    const link = { id: nextId++, ...fields(input), createdAt: new Date().toISOString() };
    links = [...links, link];
    return json(201, link);
  }
  const found = links.find((l) => l.id === id);
  if (!found) return json(404, { error: "link not found", code: "not_found" });
  if (method === "DELETE") {
    links = links.filter((l) => l.id !== id);
    return new Response(null, { status: 204 });
  }
  const updated = { ...found, ...fields(input) };
  links = links.map((l) => (l.id === id ? updated : l));
  return json(200, updated);
}
