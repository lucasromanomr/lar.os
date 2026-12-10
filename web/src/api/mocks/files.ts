// Mock of `GET /api/v1/files/list`: a few read-only folders, enough to try the Files app and the
// audio player. Downloads and thumbnails are not mocked (an <audio> element does not go through fetch).
import type { EntryDto } from "../generated/EntryDto";
import { failure, json, type MockRoute } from "./respond";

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

export const filesMock: MockRoute = (method, url) => {
  if (method !== "GET" || url.pathname !== "/api/v1/files/list") return undefined;
  const path = url.searchParams.get("path") ?? "";
  const entries = TREE[path];
  return entries ? json(200, { path, entries }) : failure(404, "not_found", "folder not found");
};
