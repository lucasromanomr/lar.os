import { describe, expect, it } from "vitest";
import type { AppDto } from "@/api/apps";
import { appMenuEntries, type AppMenuEntry } from "./appMenuEntries";

const app = (status: AppDto["status"]) => ({ id: "web", name: "Web", status }) as AppDto;
const keys = (entries: AppMenuEntry[]) => entries.filter((e) => e !== "separator").map((e) => e.key);
const find = (entries: AppMenuEntry[], key: string) => entries.find((e) => e !== "separator" && e.key === key);

describe("app context menu", () => {
  it("offers stop for a running app and start for a stopped one", () => {
    expect(keys(appMenuEntries(app("running"), { url: "http://x", updatable: false, locked: false }))).toEqual([
      "installed.open", "appMenu.openInWindow", "webPage.openInBrowser", "installed.stop", "installed.restart", "installed.menu.settings", "installed.menu.compose", "appMenu.ports", "appMenu.env", "installed.logs", "installed.menu.uninstall",
    ]);
    expect(keys(appMenuEntries(app("stopped"), { url: null, updatable: false, locked: false }))).toContain("installed.start");
  });

  it("adds Update only when there is one", () => {
    expect(find(appMenuEntries(app("running"), { url: null, updatable: true, locked: false }), "installed.updateBadge")).toBeTruthy();
  });

  it("locks every change while a job runs, but keeps settings and logs reachable", () => {
    const entries = appMenuEntries(app("running"), { url: null, updatable: true, locked: true });
    for (const key of ["installed.stop", "installed.restart", "installed.updateBadge", "installed.menu.uninstall"]) {
      expect(find(entries, key)).toMatchObject({ disabled: true });
    }
    expect(find(entries, "installed.menu.settings")).toMatchObject({ disabled: false });
    expect(find(entries, "installed.open")).toMatchObject({ disabled: true });
    expect(find(entries, "appMenu.openInWindow")).toMatchObject({ disabled: true });
    expect(find(entries, "webPage.openInBrowser")).toMatchObject({ disabled: true });
  });

  it("offers the running job's log, named after an install or any other job", () => {
    const base = { url: "http://x", updatable: false, locked: true };
    expect(find(appMenuEntries(app("running"), { ...base, job: "remove" }), "installed.open")).toMatchObject({ disabled: true });
    expect(find(appMenuEntries(app("running"), { ...base, job: "install" }), "appMenu.installLog")).toMatchObject({ action: { kind: "settings", section: "joblog" }, disabled: false });
    expect(find(appMenuEntries(app("running"), { ...base, job: "update" }), "appMenu.jobLog")).toBeTruthy();
    expect(keys(appMenuEntries(app("running"), { ...base, job: null }))).not.toContain("appMenu.jobLog");
  });
  it("offers a new tab instead of a window when the app always opens in a window", () => {
    const always = { ...app("running"), openInWindow: true } as AppDto;
    const entries = appMenuEntries(always, { url: "http://x", updatable: false, locked: false });
    expect(find(entries, "appMenu.openInTab")).toMatchObject({ action: { kind: "tab" }, disabled: false });
    expect(find(entries, "appMenu.openInWindow")).toBeUndefined();
    expect(find(entries, "webPage.openInBrowser")).toMatchObject({ action: { kind: "browser" }, disabled: false });
  });
});
