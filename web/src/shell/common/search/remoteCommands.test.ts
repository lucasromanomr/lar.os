import { describe, expect, it, vi } from "vitest";
import type { StoreAppSummaryDto } from "@/api/apps";
import type { EntryDto } from "@/api/generated/EntryDto";
import { fileCommands, REMOTE_LIMIT, searchesServer, storeCommands } from "./remoteCommands";

const storeApp = (id: string): StoreAppSummaryDto => ({ id, storeId: "casaos", name: id, tagline: `${id} tagline`, category: "Media", developer: "", icon: `/i/${id}.png`, thumbnail: null, architectures: [], version: "1", webPort: null, updatedAt: null, runsHere: true, systemAccess: false });
const entry = (path: string, kind: EntryDto["kind"]): EntryDto => ({ name: path.split("/").at(-1)!, path, kind, sizeBytes: 0, modified: "" });

describe("searchesServer", () => {
  it("asks the server from two characters on", () => {
    expect(searchesServer(" a ")).toBe(false);
    expect(searchesServer("ab")).toBe(true);
  });
});

describe("storeCommands", () => {
  it("skips installed apps, keeps a few and opens the Store page", () => {
    const open = vi.fn();
    const apps = ["plex", "jellyfin", "a", "b", "c", "d", "e"].map(storeApp);
    const commands = storeCommands(apps, new Set(["jellyfin"]), open);
    expect(commands).toHaveLength(REMOTE_LIMIT);
    expect(commands.map((c) => c.title)).not.toContain("jellyfin");
    expect(commands[0]?.subtitle).toBe("plex tagline");
    commands[0]?.run();
    expect(open).toHaveBeenCalledWith("plex");
  });
});

describe("fileCommands", () => {
  it("opens a folder itself and a file's parent folder", () => {
    const open = vi.fn();
    const [folder, file, top] = fileCommands([entry("Media/Films", "dir"), entry("Media/Films/a.mkv", "file"), entry("notes.txt", "file")], open);
    expect(folder?.kind).toBe("folder");
    expect(file?.subtitle).toBe("/Media/Films");
    expect(top?.subtitle).toBe("Home");
    folder?.run();
    file?.run();
    top?.run();
    expect(open.mock.calls).toEqual([["Media/Films"], ["Media/Films", "Media/Films/a.mkv"], ["", "notes.txt"]]);
  });
});
