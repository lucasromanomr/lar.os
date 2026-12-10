import { describe, expect, it } from "vitest";
import type { ShareDto } from "@/api/generated/ShareDto";
import type { ShareLinkDto } from "@/api/generated/ShareLinkDto";
import { buildMarks } from "./shareMarks";

const share = (path: string): ShareDto => ({ id: 1, name: "Media", path, readOnly: false, guestAccess: false, users: [] });
const link = (path: string, active = true): ShareLinkDto => ({
  id: 1, path, name: "x", isFolder: true, createdAt: "", expiresAt: null, maxDownloads: null, downloads: 0, hasPassword: false, active,
});

describe("buildMarks", () => {
  it("joins network shares and active links by path", () => {
    const marks = buildMarks([share("Media")], [link("Media"), link("Media"), link("Docs", false), link("Photos")]);
    expect(marks.get("Media")).toEqual({ network: share("Media"), links: 2 });
    expect(marks.get("Photos")).toEqual({ network: null, links: 1 });
    expect(marks.has("Docs")).toBe(false);
  });
});
