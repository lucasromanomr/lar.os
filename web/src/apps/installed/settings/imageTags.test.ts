import { describe, expect, it } from "vitest";
import { editTags, validTag } from "./imageTags";

describe("image tag choices", () => {
  const service = { service: "web", imageTag: "latest", restart: null, network: "default" as const, memory: null, binds: [], env: [], labels: [] };
  const settings = {
    fileServices: [service, { ...service, service: "db", imageTag: "16" }, { ...service, service: "fixed", imageTag: null }],
    imageTags: [{ service: "db", tag: "15" }],
  };

  it("accepts a single Docker tag or a blank reset, with no image paths or substitutions", () => {
    for (const tag of ["", "1.5", "latest", "_1", "v2-alpine", "A".repeat(128)]) expect(validTag(tag)).toBe(true);
    for (const tag of [" ", "1.5 ", ".dev", "-latest", "db:1", "x/y", "1@sha256:abc", "${TAG}", "à", "a".repeat(129)]) expect(validTag(tag)).toBe(false);
  });

  it("keeps every other override, even when choosing today's default explicitly", () => {
    expect(editTags(settings, new Map([["web", "latest"]]))).toMatchObject({
      changed: true, valid: true, imageTags: [...settings.imageTags, { service: "web", tag: "latest" }],
    });
    expect(editTags(settings, new Map([["db", ""]]))).toMatchObject({ changed: true, imageTags: [] });
    expect(editTags(settings, new Map([["web", "x/y"]]))).toMatchObject({ changed: true, valid: false });
  });

  it("ignores stale edits to a removed service or a service with a digest", () => {
    expect(editTags(settings, new Map([["missing", "1"], ["fixed", "2"], ["db", "15"]]))).toMatchObject({
      changed: false, imageTags: settings.imageTags,
    });
  });
});
