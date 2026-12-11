import { describe, expect, it, vi } from "vitest";
import { APPS } from "@/apps/registry";
import { PAGES } from "@/apps/settings/pages";
import { buildCommands } from "./commands";
import { rank } from "./rank";

describe("buildCommands", () => {
  const ctx = { openApp: vi.fn(), openSettings: vi.fn(), setTheme: vi.fn(), showMissionControl: vi.fn(), signOut: vi.fn() };
  const commands = buildCommands(ctx);

  it("lists every app, then every Settings page and option, then actions", () => {
    const kinds = commands.map((c) => c.kind);
    expect(kinds.slice(0, APPS.length).every((k) => k === "app")).toBe(true);
    expect(kinds.slice(APPS.length, APPS.length + PAGES.length).every((k) => k === "setting")).toBe(true);
    expect(kinds.at(-1)).toBe("action");
  });

  it("wires each command to its action", () => {
    commands.find((c) => c.id === `app:${APPS[0]!.id}`)?.run();
    expect(ctx.openApp).toHaveBeenCalledWith(APPS[0]!.id);
    commands.find((c) => c.id === "setting:appearance")?.run();
    expect(ctx.openSettings).toHaveBeenCalledWith("appearance");
    commands.find((c) => c.id === "theme:dark")?.run();
    expect(ctx.setTheme).toHaveBeenCalledWith("dark");
    commands.find((c) => c.id === "mission-control")?.run();
    expect(ctx.showMissionControl).toHaveBeenCalledOnce();
    commands.find((c) => c.id === "sign-out")?.run();
    expect(ctx.signOut).toHaveBeenCalledOnce();
  });

  it("finds an option inside a Settings page and opens that page", () => {
    const [hit] = rank(commands, "time zone");
    expect(hit?.title).toBe("Time zone");
    expect(hit?.subtitle).toBe("Settings › General");
    hit?.run();
    expect(ctx.openSettings).toHaveBeenLastCalledWith("general");
  });

  it("leaves Mission Control out where the shell has none", () => {
    const handheld = buildCommands({ ...ctx, showMissionControl: undefined });
    expect(handheld.some((c) => c.id === "mission-control")).toBe(false);
  });
});
