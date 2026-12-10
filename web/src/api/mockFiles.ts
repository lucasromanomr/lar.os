// In-memory file tree for `VITE_MOCK=1`, answering the `/api/v1/files/*` routes like the server.

import type { EntryDto } from "./generated/EntryDto";
import type { TrashItemDto } from "./generated/TrashItemDto";

type Node = { kind: "file" | "dir"; size: number; modified: string };

const KiB = 1024;
const MiB = 1024 ** 2;
const GiB = 1024 ** 3;
const day = 86_400_000;
const now = Date.now();
const at = (daysAgo: number) => new Date(now - daysAgo * day - (daysAgo * 7919) % day).toISOString();

const SEED: [string, number, number][] = [
  // path, size (-1 = folder), days ago
  ["Documents", -1, 2],
  ["Documents/Contrato de aluguel.pdf", 1.2 * MiB, 40],
  ["Documents/Orçamento 2026.xlsx", 88 * KiB, 3],
  ["Documents/Notas.md", 6 * KiB, 1],
  ["Documents/Receitas", -1, 12],
  ["Documents/Receitas/Pão de fermentação natural.md", 9 * KiB, 12],
  ["Documents/Receitas/Moqueca.md", 4 * KiB, 30],
  ["Documents/Impostos", -1, 90],
  ["Documents/Impostos/Declaração 2026.pdf", 640 * KiB, 90],
  ["Downloads", -1, 0],
  ["Downloads/ubuntu-24.04-live-server-arm64.iso", 2.6 * GiB, 5],
  ["Downloads/raspios-bookworm-arm64.img.xz", 1.1 * GiB, 18],
  ["Downloads/manual-roteador.pdf", 3.4 * MiB, 7],
  ["Downloads/wallpaper.png", 4.8 * MiB, 0],
  ["Media", -1, 4],
  ["Media/Filmes", -1, 20],
  ["Media/Filmes/Cidade de Deus (2002).mkv", 4.3 * GiB, 200],
  ["Media/Filmes/Central do Brasil (1998).mp4", 2.1 * GiB, 210],
  ["Media/Músicas", -1, 9],
  ["Media/Músicas/Águas de Março.flac", 31 * MiB, 9],
  ["Media/Músicas/Garota de Ipanema.mp3", 7.2 * MiB, 9],
  ["Media/Fotos", -1, 4],
  ["Media/Fotos/Praia 2026", -1, 4],
  ["Media/Fotos/IMG_4021.HEIC", 3.1 * MiB, 4],
  ["Media/Fotos/IMG_4022.jpg", 2.7 * MiB, 4],
  ["Media/Fotos/IMG_4023.jpg", 2.9 * MiB, 4],
  ["Media/Fotos/aniversario.mov", 182 * MiB, 33],
  ["Backups", -1, 1],
  ["Backups/lar-2026-12-09.tar.zst", 820 * MiB, 1],
  ["Backups/lar-2026-12-02.tar.zst", 814 * MiB, 8],
  ["docker-compose.yml", 2 * KiB, 6],
  ["LEIA-ME.txt", 1 * KiB, 60],
];

const tree = new Map<string, Node>(
  SEED.map(([path, size, ago]) => [
    path,
    { kind: size < 0 ? "dir" : "file", size: Math.max(0, Math.round(size)), modified: at(ago) },
  ]),
);
let trash: (TrashItemDto & { nodes: [string, Node][] })[] = [
  {
    id: 1,
    originalPath: "Downloads/old-invoice.pdf",
    name: "old-invoice.pdf",
    kind: "file",
    sizeBytes: 210 * KiB,
    trashedAt: at(2),
    nodes: [["Downloads/old-invoice.pdf", { kind: "file", size: 210 * KiB, modified: at(30) }]],
  },
];
let nextTrashId = 2;

const parentOf = (path: string) => path.split("/").slice(0, -1).join("/");
const nameOf = (path: string) => path.split("/").pop() ?? "";
const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);
const isDir = (path: string) => path === "" || tree.get(path)?.kind === "dir";

function entry(path: string): EntryDto {
  const node = tree.get(path)!;
  const sizeBytes =
    node.kind === "dir"
      ? [...tree].filter(([p, n]) => p.startsWith(`${path}/`) && n.kind === "file").reduce((a, [, n]) => a + n.size, 0)
      : node.size;
  return { name: nameOf(path), path, kind: node.kind, sizeBytes, modified: node.modified };
}

function subtree(path: string): [string, Node][] {
  return [...tree].filter(([p]) => p === path || p.startsWith(`${path}/`));
}

function relocate(from: string, to: string) {
  for (const [p, n] of subtree(from)) {
    tree.delete(p);
    tree.set(to + p.slice(from.length), n);
  }
}

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}
const fail = (status: number, code: string, error: string) => json(status, { error, code });
const bad = (path: unknown) =>
  typeof path !== "string" || path.startsWith("/") || path.split("/").some((s) => s === ".." || s === ".");

export function filesRoute(method: string, url: URL, body: unknown, rawBody: unknown): Response {
  const route = url.pathname.replace("/api/v1/files", "");
  const b = (body ?? {}) as Record<string, string>;

  if (method === "GET" && route === "/list") {
    const dir = url.searchParams.get("path") ?? "";
    if (bad(dir)) return fail(400, "invalid", "invalid path");
    if (!isDir(dir)) return fail(404, "not_found", "no such folder");
    const entries = [...tree.keys()]
      .filter((p) => parentOf(p) === dir && p !== "")
      .map(entry)
      .sort((a, z) => (a.kind === "dir" ? 0 : 1) - (z.kind === "dir" ? 0 : 1) || a.name.localeCompare(z.name));
    return json(200, { path: dir, entries });
  }
  if (method === "POST" && route === "/mkdir") {
    if (bad(b.path)) return fail(400, "invalid", "invalid path");
    if (tree.has(b.path!)) return fail(409, "conflict", "already exists");
    if (!isDir(parentOf(b.path!))) return fail(404, "not_found", "no parent");
    tree.set(b.path!, { kind: "dir", size: 0, modified: new Date().toISOString() });
    return json(201, entry(b.path!));
  }
  if (method === "POST" && route === "/rename") {
    const target = join(parentOf(b.path ?? ""), b.newName ?? "");
    if (!b.newName || b.newName.includes("/")) return fail(400, "invalid", "invalid name");
    if (!tree.has(b.path ?? "")) return fail(404, "not_found", "not found");
    if (tree.has(target)) return fail(409, "conflict", "name taken");
    relocate(b.path!, target);
    return json(200, entry(target));
  }
  if (method === "POST" && route === "/move") {
    const from = b.from ?? "";
    const target = join(b.toDir ?? "", nameOf(from));
    if (!tree.has(from) || !isDir(b.toDir ?? "")) return fail(404, "not_found", "not found");
    if ((b.toDir ?? "") === from || (b.toDir ?? "").startsWith(`${from}/`)) return fail(400, "invalid", "into itself");
    if (tree.has(target)) return fail(409, "conflict", "name taken");
    relocate(from, target);
    return json(200, entry(target));
  }
  if (method === "POST" && route === "/trash") {
    const path = b.path ?? "";
    if (!tree.has(path)) return fail(404, "not_found", "not found");
    const e = entry(path);
    const nodes = subtree(path);
    nodes.forEach(([p]) => tree.delete(p));
    const id = nextTrashId++;
    trash = [
      { id, originalPath: path, name: e.name, kind: e.kind, sizeBytes: e.sizeBytes, trashedAt: new Date().toISOString(), nodes },
      ...trash,
    ];
    return json(200, { id });
  }
  if (method === "GET" && route === "/trash") {
    return json(200, trash.map(({ nodes: _nodes, ...item }) => item));
  }
  const restore = /^\/trash\/(\d+)\/restore$/.exec(route);
  const item = /^\/trash\/(\d+)$/.exec(route);
  if (method === "POST" && restore) {
    const found = trash.find((t) => t.id === Number(restore[1]));
    if (!found) return fail(404, "not_found", "not found");
    if (tree.has(found.originalPath)) return fail(409, "conflict", "something is there");
    found.nodes.forEach(([p, n]) => tree.set(p, n));
    trash = trash.filter((t) => t !== found);
    return json(200, entry(found.originalPath));
  }
  if (method === "DELETE" && item) {
    trash = trash.filter((t) => t.id !== Number(item[1]));
    return new Response(null, { status: 204 });
  }
  if (method === "POST" && route === "/upload") {
    const dir = url.searchParams.get("dir") ?? "";
    const name = url.searchParams.get("name") ?? "";
    const path = join(dir, name);
    if (!name || name.includes("/")) return fail(400, "invalid", "invalid name");
    if (!isDir(dir)) return fail(404, "not_found", "no such folder");
    if (tree.has(path) && url.searchParams.get("overwrite") !== "1") return fail(409, "conflict", "exists");
    const size = rawBody instanceof Blob ? rawBody.size : 0;
    tree.set(path, { kind: "file", size, modified: new Date().toISOString() });
    return json(201, entry(path));
  }
  return fail(404, "not_found", "not found");
}
