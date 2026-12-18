import { describe, expect, it } from "vitest";
import type { AppPresenceDto, PresenceDto } from "@/api/appJobs";
import * as icons from "@/design/icons";
import en from "@/i18n/en.json";
import { queuedJob } from "./queued";
import { pendingInstalls } from "./jobs";
import { activePresence, applyPresenceEvent, jobPresence, mergePresence, presenceBadge, presencePercent } from "./presence";

const entry = (appId: string, presence: PresenceDto = "running", progress: number | null = null): AppPresenceDto => ({
  appId, appName: appId, appIcon: null, presence, ghost: presence === "installing", progress, jobId: progress === null ? null : 1, jobKind: null, jobPhase: null,
});

const glyphs = new Map(Object.entries(icons));
const labels = new Map(Object.entries(en));
const ALL: PresenceDto[] = ["installing", "updating", "reconfiguring", "removing", "preparing", "unavailable", "running", "stopped", "restarting", "partial", "error", "unknown"];

describe("presenceBadge", () => {
  it("gives every presence a real glyph and a translated label", () => {
    for (const presence of ALL) {
      const badge = presenceBadge(presence);
      expect(glyphs.get(badge.icon)).toBeDefined();
      expect(labels.get(badge.labelKey)).toBeTruthy();
    }
  });

  it("names the presence of each job kind like the server", () => {
    expect(["install", "update", "rollback", "reconfigure", "remove"].map((k) => jobPresence(k as never))).toEqual(["installing", "updating", "updating", "reconfiguring", "removing"]);
  });

  it("marks work under way as busy and colours failures red", () => {
    expect(presenceBadge("installing")).toMatchObject({ tone: "accent", icon: "Download", busy: true });
    expect(presenceBadge("running")).toMatchObject({ tone: "success", busy: false });
    expect(presenceBadge("error").tone).toBe("danger");
    expect(presenceBadge("restarting").busy).toBe(true);
  });
});

describe("presence list", () => {
  it("replaces, adds and removes entries from live events", () => {
    const apps = [entry("a"), entry("b", "stopped")];
    expect(applyPresenceEvent(apps, { appId: "b", entry: entry("b", "running") })[1]?.presence).toBe("running");
    expect(applyPresenceEvent(apps, { appId: "c", entry: entry("c", "installing", 0.1) }).map((a) => a.appId)).toEqual(["a", "b", "c"]);
    expect(applyPresenceEvent(apps, { appId: "a", entry: null }).map((a) => a.appId)).toEqual(["b"]);
  });

  it("keeps what live events said over an older answer", () => {
    const current = [entry("a", "updating", 0.5), entry("c", "installing", 0.2)];
    const answer = [entry("a", "running"), entry("b"), entry("gone", "installing", 0)];
    const merged = mergePresence(current, answer, new Set(["a", "c", "gone"]));
    expect(merged.map((m) => [m.appId, m.presence])).toEqual([["a", "updating"], ["b", "running"], ["c", "installing"]]);
  });

  it("reads progress in whole percent", () => {
    expect(presencePercent(entry("a", "installing", 0.456))).toBe(46);
    expect(presencePercent(entry("a"))).toBeNull();
  });
});

describe("pending installations", () => {
  const job = queuedJob({ jobId: 1, appId: "a" }, "install", { name: "Notes" });
  const jobs = new Map([["a", job]]);

  it("keeps the preparation phase on an icon while the page starts", () => {
    const preparing = new Map([["a", { ...job, phase: "preparing" as const }]]);
    expect(activePresence([], preparing, true).get("a")?.presence).toBe("preparing");
    expect(presenceBadge("preparing").busy).toBe(true);
    expect(presenceBadge("unavailable")).toMatchObject({ tone: "warning", busy: false });
  });

  it("adds a ticket immediately, without duplicating a committed app or hiding real progress", () => {
    expect(activePresence([], jobs, false).get("a")).toMatchObject({ appName: "Notes", ghost: true, progress: 0 });
    expect(pendingInstalls(jobs, [])).toEqual([job]);
    expect(pendingInstalls(jobs, [{ id: "a" }])).toEqual([]);
    expect(activePresence([entry("a", "installing", 0.37)], jobs, false).get("a")?.progress).toBe(0.37);
  });

  it("clears a failed install immediately and a successful one with the fresh list", () => {
    const old = entry("a", "installing", 0.6);
    const failed = new Map([["a", { ...job, phase: "failed" as const }]]);
    const done = new Map([["a", { ...job, phase: "done" as const }]]);
    expect(pendingInstalls(done, [])).toEqual([]);
    expect(activePresence([old], failed, true).has("a")).toBe(false);
    expect(activePresence([old], done, true).has("a")).toBe(true);
    expect(activePresence([old], done, false).has("a")).toBe(false);
    expect(activePresence([{ ...old, jobId: 2 }], done, false).has("a")).toBe(true);
  });
});
