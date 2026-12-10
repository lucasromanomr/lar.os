// Mock of `/api/v1/docker/space`: a Pi after a few months of app updates, with the kinds of
// leftovers the cleanup removes and the kinds it keeps. A cleanup empties what it removed.
import type { CategoryUsageDto } from "../generated/CategoryUsageDto";
import type { CleanupItemDto } from "../generated/CleanupItemDto";
import type { CleanupScopeDto } from "../generated/CleanupScopeDto";
import type { KeptItemDto } from "../generated/KeptItemDto";
import { failure, json, type MockRoute } from "./respond";

const MB = 1024 ** 2;
const GB = 1024 ** 3;

const item = (kind: CleanupItemDto["kind"], id: string, name: string, sizeBytes: number): CleanupItemDto => ({ kind, id, name, sizeBytes });

let removable: CleanupItemDto[] = [
  item("container", "c1", "immich_migrate_once", 12 * MB),
  item("container", "c2", "jellyfin-test", 48 * MB),
  item("image", "sha256:a1", "ghcr.io/immich-app/immich-server:v1.118.0", 1.21 * GB),
  item("image", "sha256:a2", "lscr.io/linuxserver/jellyfin:10.9.11", 742 * MB),
  item("image", "sha256:a3", "nextcloud:29-apache", 1.08 * GB),
  item("image", "sha256:a4", "a4f6b19c2e01", 318 * MB),
  item("volume", "8c1f04b2d9e3a7c6f5e4d3c2b1a0f9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3e2", "8c1f04b2d9e3a7c6f5e4d3c2b1a0f9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3e2", 356 * MB),
  item("volume", "old_db", "nextcloud_db", 2.4 * GB),
  item("buildCache", "build-cache", "build cache", 612 * MB),
];

const kept: KeptItemDto[] = [
  { item: item("image", "sha256:b1", "ghcr.io/immich-app/immich-server:v1.119.1", 1.24 * GB), reason: "inUse" },
  { item: item("image", "sha256:b2", "lar-rollback/immich-immich-server:prev", 1.21 * GB), reason: "rollback" },
  { item: item("image", "sha256:b3", "postgres:16-alpine", 248 * MB), reason: "appImage" },
  { item: item("image", "sha256:b4", "homeio/dashboard:2.0", 210 * MB), reason: "legacy" },
  { item: item("container", "c3", "immich_postgres", 3 * MB), reason: "installedApp" },
  { item: item("container", "c4", "jellyfin.homeio-parked.unless-stopped", 21 * MB), reason: "legacy" },
  { item: item("volume", "homeio_db", "homeio_db", 820 * MB), reason: "legacy" },
  { item: item("volume", "lar-immich_pgdata", "lar-immich_pgdata", 3.1 * GB), reason: "installedApp" },
  { item: item("volume", "portainer_data", "portainer_data", 4 * MB), reason: "unknownOwner" },
];

let auto = { enabled: false, lastRunAt: null as string | null };

function category(kind: CleanupItemDto["kind"], base: number, count: number): CategoryUsageDto {
  const gone = removable.filter((i) => i.kind === kind);
  const reclaimable = gone.reduce((s, i) => s + i.sizeBytes, 0);
  return { count: count + gone.length, sizeBytes: base + reclaimable, unusedCount: gone.length + 1, unusedBytes: reclaimable + 120 * MB, reclaimableCount: gone.length, reclaimableBytes: reclaimable };
}

function usage() {
  const parts = { images: category("image", 7.6 * GB, 14), containers: category("container", 180 * MB, 11), volumes: category("volume", 6.3 * GB, 9), buildCache: category("buildCache", 40 * MB, 3) };
  const reclaimableBytes = Object.values(parts).reduce((s, c) => s + c.reclaimableBytes, 0);
  return { ...parts, reclaimableBytes };
}

const KIND_OF_SCOPE: Record<keyof CleanupScopeDto, CleanupItemDto["kind"]> = { images: "image", volumes: "volume", buildCache: "buildCache", stoppedContainers: "container" };

function inScope(scope: CleanupScopeDto): (i: CleanupItemDto) => boolean {
  const kinds = (Object.keys(KIND_OF_SCOPE) as (keyof CleanupScopeDto)[]).filter((k) => scope[k]).map((k) => KIND_OF_SCOPE[k]);
  return (i) => kinds.includes(i.kind);
}

function plan(scope: CleanupScopeDto) {
  const remove = removable.filter(inScope(scope));
  return { remove, kept: kept.filter((k) => inScope(scope)(k.item)), reclaimableBytes: remove.reduce((s, i) => s + i.sizeBytes, 0) };
}

/** Answers Docker space requests. */
export const dockerSpaceMock: MockRoute = (method, url, body) => {
  const path = url.pathname.replace(/^\/api\/v1\/docker\/space/, "");
  if (!url.pathname.startsWith("/api/v1/docker/space")) return undefined;
  if (method === "GET" && path === "") return json(200, usage());
  if (method === "GET" && path === "/auto") return json(200, auto);
  if (method === "PUT" && path === "/auto") {
    auto = { ...auto, enabled: (body as { enabled: boolean }).enabled };
    return json(200, auto);
  }
  const scope = body as CleanupScopeDto;
  if (method === "POST" && !Object.values(scope).some(Boolean)) return failure(400, "docker_cleanup_empty", "choose at least one category");
  if (method === "POST" && path === "/preview") return json(200, plan(scope));
  if (method === "POST" && path === "/clean") {
    const { remove, reclaimableBytes } = plan(scope);
    removable = removable.filter((i) => !remove.includes(i));
    return json(200, { removed: remove, failed: [], freedBytes: reclaimableBytes });
  }
  return undefined;
};
