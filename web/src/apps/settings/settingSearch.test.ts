import { afterEach, describe, expect, it, vi } from "vitest";
import { setCurrentUser } from "@/auth/currentUser";
import { PAGES } from "./pages";
import { SECTION_KEYS } from "./searchIndex";
import { searchSettings } from "./settingSearch";

afterEach(() => setCurrentUser(null));

describe("Settings search", () => {
  it("finds pages, categories, internal headings and related controls", () => {
    expect(searchSettings("network")[0]?.pageId).toBe("network");
    expect(searchSettings("system").some((m) => m.pageId === "general")).toBe(true);
    expect(searchSettings("  ApPÉArance   DENsity  ")[0]?.anchor).toBe("settings.appearance.density");
    expect(searchSettings("passkeys")[0]?.anchor).toBe("settings.account.security");
    expect(searchSettings("  ")).toEqual([]);
    expect(searchSettings("nothing to find")).toEqual([]);
  });

  it("does not expose administrator pages or administrator-only file groups", () => {
    setCurrentUser({ username: "ana", role: "member" });
    expect(searchSettings("passkeys")).toHaveLength(1);
    expect(searchSettings("appearance")).toEqual([]);
    expect(searchSettings("advanced")).toEqual([]);
    expect(searchSettings("acceleration")).toEqual([]);
    expect(searchSettings("files search")).toEqual([]);
  });

  it("finds Cloudflare under Remote access when searching for tunnel", () => {
    expect(searchSettings("tunnel")).toContainEqual(expect.objectContaining({ pageId: "remote", anchor: "settings.remote.tunnel" }));
  });

  it("finds Cloudflare under Remote access when searching for túnel in Portuguese", async () => {
    vi.stubGlobal("navigator", { language: "pt-BR" });
    vi.resetModules();
    try {
      const { searchSettings: searchInPortuguese } = await import("./settingSearch");
      expect(searchInPortuguese("túnel")).toContainEqual(expect.objectContaining({ pageId: "remote", anchor: "settings.remote.tunnel" }));
    } finally {
      vi.unstubAllGlobals();
      vi.resetModules();
    }
  });

  it("associates unique anchors with real pages", () => {
    const keys = Object.values(SECTION_KEYS).flat();
    expect(new Set(keys).size).toBe(keys.length);
    for (const id of Object.keys(SECTION_KEYS)) expect(PAGES.some((p) => p.id === id)).toBe(true);
  });
});
