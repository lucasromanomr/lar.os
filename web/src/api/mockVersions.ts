// Fake image versions for `VITE_MOCK=1`: a store app with a new version, an imported app on
// `latest` with a new build, and an app on `stable` that can be pinned.
import type { AppSettingsDto } from "./generated/AppSettingsDto";
import type { AppUpdateDto } from "./generated/AppUpdateDto";
import type { AppVersionsDto } from "./generated/AppVersionsDto";
import type { ServiceImageDto } from "./generated/ServiceImageDto";

const DAY_MS = 24 * 60 * 60 * 1000;

const service = (over: Partial<ServiceImageDto> & Pick<ServiceImageDto, "service" | "image" | "currentVersion">): ServiceImageDto => ({
  tag: null,
  moving: false,
  pinned: false,
  currentDigest: "sha256:5a6b7c8d",
  builtAt: null,
  kind: null,
  availableVersion: null,
  availableDigest: null,
  ...over,
});

function services(id: string, updated: boolean, pinned: boolean): ServiceImageDto[] {
  const fresh = !updated && !pinned;
  switch (id) {
    case "movie-night":
      return [service({ service: id, image: `example/${id}`, tag: updated ? "1.5.0" : "1.4.2", currentVersion: updated ? "1.5.0" : "1.4.2", ...(updated ? {} : { kind: "version", availableVersion: "1.5.0" }) })];
    case "home-brain":
      return [
        service({ service: id, image: `example/${id}`, tag: "latest", moving: true, pinned, currentVersion: "sha256:ab12cd34", currentDigest: "sha256:ab12cd34", builtAt: new Date(Date.now() - 12 * DAY_MS).toISOString(), ...(fresh ? { kind: "newBuild", availableDigest: "sha256:9f8e7d6c" } : {}) }),
        service({ service: `${id}-db`, image: "postgres", tag: "16", currentVersion: "16.4" }),
      ];
    default:
      return [service({ service: id, image: `example/${id}`, tag: "stable", moving: true, pinned, currentVersion: "2.1.0" })];
  }
}

/** `GET /api/v1/apps/{id}/versions`. */
export function mockVersions(id: string, updated: boolean, pinned: boolean, tags: AppSettingsDto["imageTags"]): AppVersionsDto {
  const images = services(id, updated, pinned).map((image) => {
    const tag = tags.find((choice) => choice.service === image.service)?.tag;
    if (!tag || tag === image.tag) return image;
    const moving = !/\d/.test(tag);
    const currentVersion = moving ? image.currentDigest ?? tag : tag;
    return { ...image, tag, moving, currentVersion, pinned, ...(image.kind === "newBuild" && { kind: null, availableDigest: null }) };
  });
  return { pinned, services: images };
}

/** `GET /api/v1/apps/updates`: the apps above with something newer. */
export function mockUpdates(updated: (id: string) => boolean, pinned: (id: string) => boolean, tags: (id: string) => AppSettingsDto["imageTags"]): AppUpdateDto[] {
  return ["movie-night", "home-brain"].flatMap((id) => {
    const found = mockVersions(id, updated(id), pinned(id), tags(id)).services;
    if (!found.some((s) => s.kind !== null)) return [];
    const newer = found.filter((s) => s.kind === "newBuild").map((s) => `${s.image}:${s.tag ?? "latest"}`);
    const storeVersion = id === "movie-night" ? "1.5.0" : null;
    // The home hub runs on the host network: its new file needs the user's approval.
    const elevated = id === "home-brain";
    const permissions = { hostNetwork: elevated, privileged: false, hostProcesses: false, dockerSocket: false, devices: [], capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated };
    return [{ appId: id, currentVersion: id === "movie-night" ? "1.4.2" : null, storeVersion, newerImages: newer, services: found, permissions, approvalRequired: elevated }];
  });
}
