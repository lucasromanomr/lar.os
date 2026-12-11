// Mock of shared folders: Ana (user 2) reads Media; a mock member (`lar.mock.role`) is Ana.
import type { SharedFolderDto } from "../generated/SharedFolderDto";
import type { SharedFolderRequest } from "../generated/SharedFolderRequest";
import { json, type MockRoute } from "./respond";

const START: ReadonlyArray<[number, SharedFolderDto[]]> = [[2, [{ id: 1, path: "Media", name: "Media", writable: false }]]];
let grants = new Map(START);
let nextId = 2;

/** Test seam: back to the starting grants. */
export function resetSharedFoldersMock(): void {
  grants = new Map(START);
  nextId = 2;
}

/** The folder behind a `space` id, for the files mock. */
export function sharedFolderPath(space: number): string | null {
  for (const list of grants.values()) {
    const found = list.find((folder) => folder.id === space);
    if (found) return found.path;
  }
  return null;
}

function replace(user: number, folders: SharedFolderRequest[]): SharedFolderDto[] {
  const old = grants.get(user) ?? [];
  const next = folders.map((f) => ({
    id: old.find((o) => o.path === f.path)?.id ?? nextId++,
    path: f.path,
    name: f.path.slice(f.path.lastIndexOf("/") + 1),
    writable: f.writable,
  }));
  grants.set(user, next);
  return next;
}

const isMember = () => globalThis.sessionStorage?.getItem("lar.mock.role") === "member";

export const sharedFoldersMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/account/shared-folders") {
    return json(200, isMember() ? (grants.get(2) ?? []).map((f) => ({ ...f, path: "" })) : []);
  }
  const match = /^\/api\/v1\/shared-folders\/users\/(\d+)$/.exec(url.pathname);
  if (!match) return undefined;
  const id = Number(match[1]);
  if (method === "PUT") return json(200, replace(id, (body as { folders: SharedFolderRequest[] }).folders));
  return json(200, grants.get(id) ?? []);
};
