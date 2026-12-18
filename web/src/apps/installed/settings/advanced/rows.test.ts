import { describe, expect, it } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { emptyRow, isCleanAbsolute, listPatch, listValid, parsePortNumber, removeAt, replaceAt, rowError, rowsOf, type PortRow } from "./rows";

const port = (hostPort: string, protocol: "tcp" | "udp" = "tcp"): PortRow => ({ service: "web", containerPort: "80", protocol, hostPort });

describe("row editing", () => {
  it("replaces and removes rows without touching the others", () => {
    expect(replaceAt(["a", "b", "c"], 1, "x")).toEqual(["a", "x", "c"]);
    expect(removeAt(["a", "b", "c"], 0)).toEqual(["b", "c"]);
    expect(emptyRow("env", "db")).toEqual({ service: "db", name: "", value: "" });
  });

  it("reads saved settings as rows with port numbers as text", () => {
    const settings = { ports: [{ service: "web", containerPort: 80, protocol: "tcp", hostPort: 8081 }], env: [], volumes: [], labels: [] } as unknown as AppSettingsDto;
    expect(rowsOf(settings).ports).toEqual([port("8081")]);
  });
});

describe("checks", () => {
  it("accepts ports from 1 to 65535 and refuses a host port used twice", () => {
    expect(parsePortNumber("65535")).toBe(65535);
    expect([parsePortNumber("0"), parsePortNumber("70000"), parsePortNumber("8a")]).toEqual([null, null, null]);
    expect(rowError("ports", [port("9000"), port("9001")], 1)).toBe("installed.advanced.error.twice");
    const rows = [port("9000"), port("9000"), port("9000", "udp")];
    expect(rows.map((_, i) => rowError("ports", rows, i))).toEqual([null, "installed.advanced.error.portTwice", null]);
    expect(rowError("ports", [port("")], 0)).toBe("installed.advanced.error.port");
  });

  it("checks variable names, folders and labels like the server", () => {
    const env = (name: string) => ({ service: "web", name, value: "" });
    expect(rowError("env", [env("_OK_1")], 0)).toBeNull();
    expect(rowError("env", [env("1BAD")], 0)).toBe("installed.advanced.error.envName");
    expect(rowError("env", [env("A"), env("A")], 1)).toBe("installed.advanced.error.twice");
    const vol = (hostPath: string, containerPath = "/x") => ({ service: "web", hostPath, containerPath, readOnly: false });
    expect(rowError("volumes", [vol("/DATA/Media")], 0)).toBeNull();
    expect(rowError("volumes", [vol("/DATA/../etc")], 0)).toBe("installed.advanced.error.hostPath");
    expect(rowError("volumes", [vol("/DATA/a", "/")], 0)).toBe("installed.advanced.error.containerPath");
    const label = (key: string) => ({ service: "web", key, value: "" });
    expect(rowError("labels", [label("traefik.enable")], 0)).toBeNull();
    expect(rowError("labels", [label("lar.component")], 0)).toBe("installed.advanced.error.labelReserved");
    expect(rowError("labels", [label("has space")], 0)).toBe("installed.advanced.error.labelKey");
    expect(isCleanAbsolute("/")).toBe(true);
    expect(isCleanAbsolute("relative")).toBe(false);
  });
});

describe("patches", () => {
  it("sends port numbers as numbers and other lists as they are", () => {
    expect(listValid("ports", [port("8081")])).toBe(true);
    expect(listPatch("ports", [port("8081")])).toEqual({ ports: [{ service: "web", protocol: "tcp", containerPort: 80, hostPort: 8081 }] });
    expect(listPatch("labels", [])).toEqual({ labels: [] });
  });
});
