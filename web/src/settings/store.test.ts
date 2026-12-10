import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, type SettingsBackend, createSettingsStore, resolveTheme, sanitize } from "./store";

describe("sanitize", () => {
  it("gives the defaults for anything that is not an object", () => {
    expect(sanitize(null)).toEqual(DEFAULT_SETTINGS);
    expect(sanitize("dark")).toEqual(DEFAULT_SETTINGS);
  });

  it("keeps valid fields and replaces invalid ones one by one", () => {
    const s = sanitize({ theme: "dark", accent: "neon", wallpaper: "aurora", dockMagnification: "yes" });
    expect(s.theme).toBe("dark");
    expect(s.accent).toBe(DEFAULT_SETTINGS.accent);
    expect(s.wallpaper).toBe("aurora");
    expect(s.dockMagnification).toBe(DEFAULT_SETTINGS.dockMagnification);
  });

  it("cleans the Dock list", () => {
    expect(sanitize({ dockApps: ["files", 3, "", "files", "monitor"] }).dockApps).toEqual(["files", "monitor"]);
  });
});

describe("resolveTheme", () => {
  it("follows the system only in auto", () => {
    expect(resolveTheme("auto", true)).toBe("dark");
    expect(resolveTheme("auto", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
  });
});

describe("createSettingsStore", () => {
  const memory = (initial: unknown) => {
    const saved: unknown[] = [];
    const backend: SettingsBackend = {
      load: async () => initial,
      save: async (s) => {
        saved.push(s);
      },
    };
    return { backend, saved };
  };

  it("starts from defaults, then loads and notifies", async () => {
    const { backend } = memory({ accent: "green" });
    const store = createSettingsStore(backend);
    let calls = 0;
    store.subscribe(() => calls++);
    expect(store.get().accent).toBe("blue");
    await store.load();
    expect(store.get().accent).toBe("green");
    expect(calls).toBe(1);
  });

  it("applies updates at once and saves them", () => {
    const { backend, saved } = memory(null);
    const store = createSettingsStore(backend);
    store.update({ theme: "dark" });
    expect(store.get().theme).toBe("dark");
    expect(saved).toHaveLength(1);
  });

  it("falls back to defaults when the backend fails", async () => {
    const store = createSettingsStore({ load: () => Promise.reject(new Error("x")), save: async () => {} });
    await store.load();
    expect(store.get()).toEqual(DEFAULT_SETTINGS);
  });
});
