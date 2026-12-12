import { afterEach, describe, expect, it } from "vitest";
import { findApp, visibleApps } from "@/apps/registry";
import { visiblePages } from "@/apps/settings/pages";
import { isAdmin, setCurrentUser } from "./currentUser";

afterEach(() => setCurrentUser(null));

describe("role-aware UI", () => {
  it("shows administrators everything", () => {
    setCurrentUser({ username: "lucas", role: "admin" });
    expect(isAdmin()).toBe(true);
    expect(findApp("terminal")).toBeDefined();
    expect(visiblePages().map((p) => p.id)).toContain("users");
  });

  it("keeps server tools away from members", () => {
    setCurrentUser({ username: "ana", role: "member" });
    expect(isAdmin()).toBe(false);
    expect(findApp("terminal")).toBeUndefined();
    expect(visibleApps().map((a) => a.id)).toEqual(["files", "settings", "about"]);
    expect(visiblePages().map((p) => p.id)).toEqual(["account", "tutorials", "files", "api"]);
  });
});
