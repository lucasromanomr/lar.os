import { describe, expect, it } from "vitest";
import { withSort } from "./sort";
import { DEFAULT_PREFS, isShown, parsePrefs } from "./filesPrefs";

describe("filesPrefs", () => {
  it("falls back to the defaults for missing or broken data", () => {
    expect(parsePrefs(null)).toEqual(DEFAULT_PREFS);
    expect(parsePrefs("{not json")).toEqual(DEFAULT_PREFS);
    expect(parsePrefs('"text"')).toEqual(DEFAULT_PREFS);
  });

  it("keeps valid fields and drops invalid ones", () => {
    const prefs = parsePrefs(JSON.stringify({ view: "list", sort: { key: "size", ascending: false }, showHidden: true, thumbnails: "no" }));
    expect(prefs.view).toBe("list");
    expect(prefs.sort).toEqual({ key: "size", ascending: false });
    expect(prefs.showHidden).toBe(true);
    expect(prefs.thumbnails).toBe(true);
    expect(parsePrefs(JSON.stringify({ sort: { key: "colour" } })).sort.key).toBe("name");
  });

  it("keeps only the player options Settings offers", () => {
    const prefs = parsePrefs(JSON.stringify({ arrowKeys: "seek", seekStep: 15, playbackRate: 1.5, rememberVolume: false }));
    expect(prefs).toMatchObject({ arrowKeys: "seek", seekStep: 15, playbackRate: 1.5, rememberVolume: false });
    const odd = parsePrefs(JSON.stringify({ arrowKeys: "up", seekStep: 7, playbackRate: "fast" }));
    expect(odd).toMatchObject({ arrowKeys: "videos", seekStep: 10, playbackRate: 1 });
  });

  it("hides dot-files unless asked", () => {
    expect(isShown(".git", DEFAULT_PREFS)).toBe(false);
    expect(isShown(".git", { showHidden: true })).toBe(true);
    expect(isShown("notes.txt", DEFAULT_PREFS)).toBe(true);
  });
});

describe("saved location sorts", () => {
  const sort = { key: "size", ascending: false } as const;

  it("ignores incomplete overrides and invalid switches", () => {
    const valid = { location: "__proto__", sort };
    const sorts = [null, {}, valid, { location: "", sort: { key: "size" } }, { location: "a", sort: { ...sort, key: "bad" } }];
    expect(parsePrefs(JSON.stringify({ sorts, showRecents: 1 }))).toMatchObject({ sorts: [valid], showRecents: true });
  });

  it("keeps the latest 100 changes, replaces duplicates and resets a single location", () => {
    const full = Array.from({ length: 100 }, (_, i) => ({ location: String(i), sort }));
    const updated = withSort(full, "99", { ...sort, ascending: true });
    const next = withSort(updated, "", sort);
    expect(next).toHaveLength(100);
    expect(next[1]).toMatchObject({ location: "99", sort: { ascending: true } });
    expect(next.at(-1)?.location).toBe("97");
    expect(withSort(next, "", null)).toEqual(next.slice(1));
    expect(parsePrefs(JSON.stringify({ sorts: [...next, ...full] })).sorts).toEqual(next);
  });
});
