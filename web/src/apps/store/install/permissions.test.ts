import { describe, expect, it } from "vitest";
import type { PermissionsDto } from "@/api/appJobs";
import { permissionLines } from "./permissions";

const none: PermissionsDto = {
  hostNetwork: false,
  privileged: false,
  hostProcesses: false,
  dockerSocket: false,
  devices: [],
  capabilities: [],
  sharedFolders: [],
  systemPaths: [],
  securityOptions: [],
  elevated: false,
};

describe("permissionLines", () => {
  it("says the app is isolated when it asks for nothing", () => {
    expect(permissionLines(none)).toEqual([{ key: "apps.store.perm.isolated", elevated: false }]);
  });

  it("puts powerful asks first and lists details", () => {
    const lines = permissionLines({ ...none, devices: ["/dev/dri", "/dev/video0"], privileged: true, elevated: true });
    expect(lines.map((l) => l.key)).toEqual(["apps.store.perm.privileged", "apps.store.perm.devices"]);
    expect(lines[0]?.elevated).toBe(true);
    expect(lines[1]?.detail).toBe("/dev/dri, /dev/video0");
  });

  it("counts devices and capabilities as elevated, like the server", () => {
    const lines = permissionLines({ ...none, devices: ["/dev/dri"], capabilities: ["NET_ADMIN"], sharedFolders: ["/DATA/Media"] });
    expect(lines.map((l) => l.elevated)).toEqual([true, true, false]);
  });

  it("marks system paths as elevated", () => {
    const [line] = permissionLines({ ...none, systemPaths: ["/etc"] });
    expect(line).toEqual({ key: "apps.store.perm.systemPaths", elevated: true, detail: "/etc" });
  });

  it("lists unconfined security options as elevated", () => {
    const [line] = permissionLines({ ...none, securityOptions: ["seccomp:unconfined"] });
    expect(line).toEqual({ key: "apps.store.perm.securityOptions", elevated: true, detail: "seccomp:unconfined" });
  });
});
