// Mock of `/api/v1/remote-mounts`: SMB works, the NFS helper is missing.
import type { CreateRemoteMountRequest } from "../generated/CreateRemoteMountRequest";
import type { RemoteMountDto } from "../generated/RemoteMountDto";
import type { UpdateRemoteMountRequest } from "../generated/UpdateRemoteMountRequest";
import { failure, json, type MockRoute, noContent } from "./respond";

let nextId = 3;
let mounts: RemoteMountDto[] = [
  {
    id: 1, name: "Family NAS", kind: "smb", host: "nas.local", share: "Photos", username: "lucas", hasPassword: true,
    version: null, readOnly: false, autoMount: true, state: "mounted", mountPoint: "/DATA/Volumes/Family NAS", error: null, missingPackage: null,
  },
  {
    id: 2, name: "Backups", kind: "nfs", host: "192.168.1.20", share: "/srv/backups", username: null, hasPassword: false,
    version: "4.1", readOnly: true, autoMount: false, state: "helperMissing", mountPoint: null, error: null, missingPackage: "nfs-common",
  },
];

function withState(mount: RemoteMountDto, mounted: boolean): RemoteMountDto {
  if (mount.kind === "nfs") return { ...mount, state: "helperMissing", missingPackage: "nfs-common", mountPoint: null };
  return { ...mount, state: mounted ? "mounted" : "unmounted", mountPoint: mounted ? `/DATA/Volumes/${mount.name}` : null };
}

function create(body: CreateRemoteMountRequest): Response {
  const mount: RemoteMountDto = {
    id: nextId++, name: body.name, kind: body.kind, host: body.host, share: body.share, username: body.username ?? null,
    hasPassword: Boolean(body.password), version: body.version ?? null, readOnly: body.readOnly ?? false,
    autoMount: body.autoMount ?? true, state: "unmounted", mountPoint: null, error: null, missingPackage: null,
  };
  const saved = withState(mount, true);
  mounts = [...mounts, saved];
  return json(201, saved);
}

function change(id: number, method: string, action: string | undefined, body: unknown): Response | undefined {
  const mount = mounts.find((m) => m.id === id);
  if (!mount) return failure(404, "not_found", "remote mount not found");
  let next: RemoteMountDto;
  if (method === "DELETE") {
    mounts = mounts.filter((m) => m.id !== id);
    return noContent();
  }
  if (method === "PATCH") {
    const patch = body as UpdateRemoteMountRequest;
    const username = patch.username === undefined ? mount.username : patch.username || null;
    next = withState({ ...mount, ...patch, username, hasPassword: username !== null && (mount.hasPassword || Boolean(patch.password)) }, mount.state === "mounted");
  } else if (action === "mount" || action === "unmount") {
    next = withState(mount, action === "mount");
  } else {
    return undefined;
  }
  mounts = mounts.map((m) => (m.id === id ? next : m));
  return json(200, next);
}

/** Answers the remote mounts routes. */
export const remoteMountsMock: MockRoute = (method, url, body) => {
  const path = url.pathname.replace(/^\/api\/v1\/remote-mounts/, "");
  if (path === url.pathname) return undefined;
  if (path === "" || path === "/") {
    return method === "POST" ? create(body as CreateRemoteMountRequest) : json(200, { smbAvailable: true, nfsAvailable: false, mounts });
  }
  if (path === "/discover") return json(200, { shares: ["Photos", "Music", "Backup", "Public"] });
  const [, id, action] = path.split("/");
  return change(Number(id), method, action, body);
};
