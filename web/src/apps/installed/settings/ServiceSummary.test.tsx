// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { bindAccess, serviceSettings } from "./serviceSettings";
import { ServiceSummary } from "./ServiceSummary";

const file = {
  service: "web", imageTag: "latest", restart: "unless-stopped" as const, memory: "128m", network: "default" as const,
  env: ["TOKEN"], labels: ["name"], binds: [{ index: 0, readOnly: true }],
};
const port = { service: "web", hostPort: 8080, containerPort: 80, protocol: "tcp" as const };
const settings: AppSettingsDto = {
  autoUpdate: false, openInWindow: false, restart: "file", memoryMib: null, readOnly: [], network: "default", gpu: "none", imagePolicy: "follow", imageTags: [],
  binds: ["/private-folder"], displayName: null, iconUrl: null, ports: [], env: [{ service: "web", name: "TOKEN", value: "private-value" }],
  volumes: [], labels: [{ service: "web", key: "name", value: "private-label" }], services: ["web", "db"], notes: { en: "private-notes", ptBr: null },
  filePorts: [port], fileServices: [file, { ...file, service: "db", network: "none", restart: null, memory: null, binds: [{ index: 0, readOnly: false }] }],
};

describe("ServiceSummary", () => {
  it("shows inherited service settings without values, paths or credentials", () => {
    const onEdit = vi.fn();
    render(<ServiceSummary settings={settings} onEdit={onEdit} />);
    expect(screen.getByText("Unless stopped")).toBeTruthy();
    expect(screen.getByText("128m")).toBeTruthy();
    expect(screen.getByText("Disconnected")).toBeTruthy();
    expect(screen.getByText("8080 → 80/TCP")).toBeTruthy();
    expect(screen.queryByText(/private-/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Runtime" }));
    expect(onEdit).toHaveBeenCalledOnce();
  });

  it("shows overrides and their originals, keeping explicit network modes", () => {
    const ports = [{ ...port, hostPort: 8081 }, { ...port, protocol: "udp" as const }];
    render(<ServiceSummary settings={{ ...settings, ports, restart: "always", memoryMib: 256, network: "shared" }} />);
    expect(screen.getByText("Shared")).toBeTruthy();
    expect(screen.getByText("Disconnected")).toBeTruthy();
    expect(screen.getByText("Compose · 128m")).toBeTruthy();
    expect(screen.getAllByText("256 MiB")).toHaveLength(2);
    expect(screen.getByText("8081 → 80/TCP, 8080 → 80/UDP")).toBeTruthy();
    expect(screen.getByText("Compose · 8080 → 80/TCP")).toBeTruthy();
  });

  it("suppresses published ports on the host network and distinguishes mixed access", () => {
    const host = serviceSettings({ ...settings, network: "host" }, file);
    expect(host.at(-1)).toMatchObject({ base: "8080 → 80/TCP", override: "Host network" });
    expect(bindAccess(settings.fileServices, 0)).toBe("mixed");
    expect(bindAccess([file], 0)).toBe("readOnly");
    expect(bindAccess([], 0)).toBe("writable");
  });
});
