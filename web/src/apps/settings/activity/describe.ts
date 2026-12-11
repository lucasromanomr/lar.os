import type { ActivityChangeDto } from "@/api/generated/ActivityChangeDto";

/** The API areas the timeline names in words; anything else shows its own path segment. */
export const AREAS = [
  "account", "apps", "automations", "backups", "cloud-drives", "disks", "dns", "docker", "energy", "files", "imports",
  "links", "network", "passkeys", "power", "remote-access", "remote-mounts", "settings", "share-links", "shares",
  "ssh", "store", "tailscale", "two-factor", "updates", "users", "vms", "volumes", "wireguard", "factory-reset",
] as const;

export type Area = (typeof AREAS)[number];

/** What the timeline shows for one change. */
export type ChangeText = {
  /** A known area (translated by the caller), or null with `raw` holding the segment. */
  area: Area | null;
  raw: string;
  /** The rest of the path, decoded and joined with " / " ("immich / restart"). */
  detail: string;
  /** "add" for POST, "edit" for PUT/PATCH, "remove" for DELETE. */
  verb: "add" | "edit" | "remove";
};

const decode = (s: string) => {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
};

/** Splits `/api/v1/<area>/<rest...>` into an area and a readable detail. */
export function describeChange(c: ActivityChangeDto): ChangeText {
  const parts = c.path.replace(/^\/api\/v1\//, "").split("/").filter(Boolean).map(decode);
  const raw = parts[0] ?? "";
  const area = (AREAS as readonly string[]).includes(raw) ? (raw as Area) : null;
  const verb = c.method === "DELETE" ? "remove" : c.method === "POST" ? "add" : "edit";
  return { area, raw, detail: parts.slice(1).join(" / "), verb };
}
