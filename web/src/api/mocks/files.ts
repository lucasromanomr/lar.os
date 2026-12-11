// Mock of `GET /api/v1/files/list` and `/search`: a few read-only folders, enough to try the Files app and the
// audio player. Downloads and thumbnails are not mocked (an <audio> element does not go through fetch).
import type { EntryDto } from "../generated/EntryDto";
import { failure, json, type MockRoute } from "./respond";
import { sharedFolderPath } from "./sharedFolders";

const DAY = 86_400_000;

function entry(path: string, kind: EntryDto["kind"], sizeBytes = 0, daysAgo = 3): EntryDto {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return { name, path, kind, sizeBytes, modified: new Date(Date.now() - daysAgo * DAY).toISOString() };
}

const ALBUM = "Media/Morning Light";
const TREE: Record<string, EntryDto[]> = {
  "": [entry("Documents", "dir"), entry("Downloads", "dir"), entry("Media", "dir")],
  Documents: [entry("Documents/Invoice 2026-11.pdf", "file", 184_220, 12), entry("Documents/Notes.md", "file", 2_410, 1), entry("Documents/Router manual.pdf", "file", 96_512, 40)],
  Downloads: [],
  Media: [entry(ALBUM, "dir")],
  [ALBUM]: [
    entry(`${ALBUM}/01 Sunrise.mp3`, "file", 7_340_032),
    entry(`${ALBUM}/02 Coffee Steam.mp3`, "file", 6_291_456),
    entry(`${ALBUM}/03 Open Window.flac`, "file", 31_457_280),
  ],
};

/** Every item whose name holds `q` (case and accents ignored), like the server's walk. */
function search(q: string): EntryDto[] {
  const fold = (text: string) => text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  return Object.values(TREE).flat().filter((item) => fold(item.name).includes(fold(q.trim())));
}

let index = { enabled: true, ready: true, activity: "idle", items: Object.values(TREE).flat().length, lastPass: new Date(Date.now() - 600_000).toISOString() };

/** `GET/PUT /api/v1/files/index` and `POST .../refresh`: the search index's switch and state. */
function indexRoute(method: string, body: unknown): Response {
  if (method === "PUT") {
    const enabled = (body as { enabled?: boolean } | null)?.enabled === true;
    index = { ...index, enabled, ready: enabled && index.ready, items: enabled ? index.items : 0 };
  }
  if (method === "POST") return index.enabled ? json(202, null) : failure(409, "file_index_off", "the file index is off");
  return json(200, index);
}

export const filesMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/files/index" || url.pathname === "/api/v1/files/index/refresh") return indexRoute(method, body);
  if (method === "GET" && url.pathname === "/api/v1/files/search") return json(200, { entries: search(url.searchParams.get("q") ?? ""), truncated: false });
  if (method !== "GET" || url.pathname !== "/api/v1/files/list") return undefined;
  const path = url.searchParams.get("path") ?? "";
  const space = url.searchParams.get("space");
  const base = space === null ? "" : sharedFolderPath(Number(space));
  if (base === null) return failure(404, "not_found", "shared folder not found");
  const full = [base, path].filter(Boolean).join("/");
  const entries = TREE[full]?.map((item) => ({ ...item, path: base ? item.path.slice(base.length + 1) : item.path }));
  return entries ? json(200, { path, entries }) : failure(404, "not_found", "folder not found");
};
