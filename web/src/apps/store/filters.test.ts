import { describe, expect, it } from "vitest";
import type { AppDto } from "@/api/apps";
import type { AppUpdateDto } from "@/api/appJobs";
import { storeInstalledCount, updatesByStoreId } from "./filters";

function app(id: string, source: AppDto["source"]): AppDto {
  return { id, name: id, icon: null, customName: false, customIcon: false, openInWindow: false, webPort: null, publicHost: null, webPath: "/", webScheme: "http", source, version: null, installedAt: "", status: "running", presence: "running", progress: null, containers: [] };
}

function update(appId: string): AppUpdateDto {
  return { appId, currentVersion: "1", storeVersion: "2", newerImages: [], services: [], permissions: {} as AppUpdateDto["permissions"], approvalRequired: false };
}

const apps = [app("films", { kind: "store", storeId: "movie-night" }), app("dns", { kind: "custom" }), app("tunes", { kind: "store", storeId: "tunes" })];

describe("updatesByStoreId", () => {
  it("keys updates by the store id the app came from", () => {
    const map = updatesByStoreId(apps, [update("films"), update("dns"), update("gone")]);
    expect([...map.keys()]).toEqual(["movie-night", "dns"]);
    expect(map.get("movie-night")?.appId).toBe("films");
  });
});

describe("storeInstalledCount", () => {
  it("counts only apps that came from the store", () => {
    expect(storeInstalledCount(apps)).toBe(2);
  });
});
