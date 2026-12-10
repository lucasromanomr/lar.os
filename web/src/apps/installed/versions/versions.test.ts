import { describe, expect, it } from "vitest";
import type { ServiceImageDto } from "@/api/appJobs";
import { ageInDays, availableText, formatAge, onlyNewBuilds, runningText } from "./versions";

const NOW = Date.parse("2026-12-10T12:00:00Z");

const image = (over: Partial<ServiceImageDto>): ServiceImageDto => ({
  service: "web",
  image: "nginx",
  tag: "latest",
  moving: true,
  pinned: false,
  currentVersion: "sha256:ab12cd34",
  currentDigest: "sha256:ab12cd34",
  builtAt: null,
  kind: null,
  availableVersion: null,
  availableDigest: null,
  ...over,
});

describe("versions", () => {
  it("counts whole days since the build", () => {
    expect(ageInDays("2026-11-28T10:00:00Z", NOW)).toBe(12);
    expect(ageInDays(null, NOW)).toBeNull();
    expect(ageInDays("nonsense", NOW)).toBeNull();
    expect(formatAge(12, "en")).toBe("12 days ago");
  });

  it("names fixed tags, labels and bare builds", () => {
    expect(runningText(image({ tag: "1.2.3", moving: false, currentVersion: "1.2.3" }), NOW, "en")).toEqual({ key: "installed.versions.fixed", vars: { version: "1.2.3" } });
    expect(runningText(image({ currentVersion: "1.27.3" }), NOW, "en")).toEqual({ key: "installed.versions.labelled", vars: { version: "1.27.3", tag: "latest" } });
    expect(runningText(image({}), NOW, "en")).toEqual({ key: "installed.versions.build", vars: { tag: "latest", build: "sha256:ab12cd34" } });
    expect(runningText(image({ builtAt: "2026-11-28T10:00:00Z" }), NOW, "en").vars).toEqual({ tag: "latest", build: "sha256:ab12cd34", age: "12 days ago" });
  });

  it("tells a new build from a new version", () => {
    expect(availableText(image({}))).toBeNull();
    expect(availableText(image({ kind: "newBuild", availableDigest: "sha256:ff" }))).toEqual({ key: "installed.versions.newBuild", vars: { tag: "latest" } });
    expect(availableText(image({ kind: "version", availableVersion: "1.3.0" }))).toEqual({ key: "installed.update", vars: { version: "1.3.0" } });
    expect(onlyNewBuilds([image({ kind: "newBuild" })])).toBe(true);
    expect(onlyNewBuilds([image({ kind: "newBuild" }), image({ kind: "version" })])).toBe(false);
    expect(onlyNewBuilds([image({})])).toBe(false);
  });
});
