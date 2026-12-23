import { describe, expect, it, vi } from "vitest";
import type { AppDto } from "@/api/apps";
import type { Link } from "@/api/links";
import { queuedJob } from "@/lib/appJobs/queued";
import { installedCommands, linkCommands } from "./appCommands";
import { rank } from "./rank";

function app(id: string, status: AppDto["status"]): AppDto {
  return { id, name: id[0]!.toUpperCase() + id.slice(1), icon: `/icons/${id}.png`, customName: false, customIcon: false, openInWindow: false, webPort: 8096, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "custom" }, version: null, installedAt: "", status, presence: "running", progress: null, containers: [] };
}

const actions = () => ({ open: vi.fn(), act: vi.fn(), settings: vi.fn() });

describe("installedCommands", () => {
  it("ranks an app's page above its actions, and finds an action by verb and name", () => {
    const spy = actions();
    const commands = installedCommands([app("jellyfin", "running"), app("immich", "stopped")], spy);
    const hits = rank(commands, "jelly");
    expect(hits[0]?.id).toBe("installed:jellyfin");
    expect(hits[0]?.src).toBe("/icons/jellyfin.png");
    hits[0]?.run();
    expect(spy.open).toHaveBeenCalledWith(expect.objectContaining({ id: "jellyfin" }));
    const [restart] = rank(commands, "restart jelly");
    expect(restart?.id).toBe("restart:jellyfin");
    restart?.run();
    expect(spy.act).toHaveBeenCalledWith(expect.objectContaining({ id: "jellyfin" }), "restart");
  });

  it("offers stop for a running app, start for a stopped one, and opens logs and settings", () => {
    const spy = actions();
    const ids = installedCommands([app("jellyfin", "running"), app("immich", "stopped")], spy).map((c) => c.id);
    expect(ids).toContain("stop:jellyfin");
    expect(ids).toContain("start:immich");
    expect(ids).not.toContain("start:jellyfin");
    const commands = installedCommands([app("jellyfin", "running")], spy);
    commands.find((c) => c.id === "logs:jellyfin")?.run();
    expect(spy.settings).toHaveBeenCalledWith("jellyfin", "logs");
  });

  it("shows the live log instead of offering conflicting actions while the app is busy", () => {
    const spy = actions();
    const jobs = new Map([["notes", queuedJob({ jobId: 42, appId: "notes" }, "reconfigure")]]);
    const commands = installedCommands([app("notes", "running")], spy, jobs);
    expect(commands).toHaveLength(1);
    commands[0]?.run();
    expect(spy.settings).toHaveBeenCalledWith("notes", "joblog");
    expect(spy.open).not.toHaveBeenCalled();
  });

  it("finds an install by name and includes it only once after it joins the installed list", () => {
    const spy = actions();
    const job = queuedJob({ jobId: 4, appId: "notes" }, "install", { name: "Paper" });
    const jobs = new Map([["notes", job]]);
    const [hit] = rank(installedCommands([], spy, jobs), "paper");
    expect(hit?.job).toBe(job);
    hit?.run();
    expect(spy.settings).toHaveBeenCalledWith("notes", "joblog");
    expect(installedCommands([app("notes", "running")], spy, jobs)).toHaveLength(1);
  });

  it("cannot restart an app whose containers are gone", () => {
    const ids = installedCommands([app("ghost", "missing")], actions()).map((c) => c.id);
    expect(ids).not.toContain("restart:ghost");
    expect(ids).toContain("logs:ghost");
  });
});

describe("linkCommands", () => {
  it("names a link by its title and shows its host", () => {
    const link: Link = { id: 3, title: "Router", url: "https://www.router.lan:8443/admin", icon: "favicon", iconUrl: null, createdAt: "" };
    const [command] = linkCommands([link]);
    expect(command?.subtitle).toBe("router.lan:8443");
    expect(rank([command!], "router.lan")).toHaveLength(1);
  });
});
