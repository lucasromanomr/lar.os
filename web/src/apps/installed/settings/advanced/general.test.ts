import { describe, expect, it } from "vitest";
import { generalDraft, generalPatch, iconError, nameError } from "./general";

describe("name and icon", () => {
  it("accepts links and server paths as icons", () => {
    expect(iconError("")).toBeNull();
    expect(iconError("https://example.com/a.png")).toBeNull();
    expect(iconError("/icons/a.png")).toBeNull();
    expect(iconError("//evil.example/a.png")).toBe("installed.advanced.error.icon");
    expect(iconError("javascript:alert(1)")).toBe("installed.advanced.error.icon");
    expect(nameError("x".repeat(65))).toBe("installed.advanced.error.name");
  });

  it("sends only what changed, with empty fields going back to the app's own", () => {
    const saved = generalDraft("Blog", null);
    expect(generalPatch(saved, { displayName: " Blog ", iconUrl: "" })).toEqual({});
    expect(generalPatch(saved, { displayName: "", iconUrl: "/i.png" })).toEqual({ displayName: null, iconUrl: "/i.png" });
  });
});
