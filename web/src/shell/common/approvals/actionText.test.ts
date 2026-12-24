import { describe, expect, it } from "vitest";
import { describeAction } from "./actionText";

const act = (method: string, path: string, body: string | null = null) => describeAction({ method, path, body });

describe("describeAction", () => {
  it("names the known changes", () => {
    expect(act("DELETE", "/api/v1/apps/jellyfin?deleteData=true")).toEqual({ key: "approvals.action.uninstallWithData", vars: { app: "jellyfin" } });
    expect(act("DELETE", "/api/v1/apps/jellyfin?deleteData=false")).toEqual({ key: "approvals.action.uninstall", vars: { app: "jellyfin" } });
    expect(act("POST", "/api/v1/power/restart")).toEqual({ key: "approvals.action.reboot" });
    expect(act("POST", "/api/v1/apps/install", "{\"storeId\":\"immich\"}")).toEqual({ key: "approvals.action.install", vars: { app: "immich" } });
    expect(act("POST", "/api/v1/apps/immich/stop")).toEqual({ key: "approvals.action.app.stop", vars: { app: "immich" } });
    expect(act("POST", "/api/v1/files/trash", "{\"path\":\"Old/a b\"}")).toEqual({ key: "approvals.action.trash", vars: { path: "Old/a b" } });
    expect(act("DELETE", "/api/v1/vms/win%2011")).toEqual({ key: "approvals.action.deleteVm", vars: { vm: "win 11" } });
  });

  it("names the app, plan and decoded file in MCP approvals", () => {
    expect(act("PUT", "/api/v1/files/text?path=Config%2Fnotes%20%26%20settings.ini", "value=1")).toEqual({ key: "approvals.action.saveText", vars: { path: "Config/notes & settings.ini" } });
    expect(act("PATCH", "/api/v1/apps/jellyfin/settings")).toEqual({ key: "approvals.action.appSettings", vars: { app: "jellyfin" } });
    expect(act("POST", "/api/v1/backups/plans/2/run")).toEqual({ key: "approvals.action.backupRun", vars: { plan: "2" } });
  });

  it("describes activation and the default for new app addresses", () => {
    const path = "/api/v1/cloudflare/app-addresses";
    const hostname = "laros.example.com";
    for (const autoNewApps of [true, false, undefined]) {
      expect(act("PUT", path, JSON.stringify({ hostname, autoNewApps }))).toEqual({
        key: autoNewApps === false ? "approvals.action.activateAppAddressesManual" : "approvals.action.activateAppAddressesAuto",
        vars: { host: hostname },
      });
    }
    expect(act("PUT", `${path}/new-apps`, '{"enabled":true}').key).toBe("approvals.action.autoNewAppAddressesOn");
    expect(act("PUT", `${path}/new-apps`, '{"enabled":false}').key).toBe("approvals.action.autoNewAppAddressesOff");
  });

  it("falls back to the area and survives odd bodies", () => {
    expect(act("PUT", "/api/v1/network/dns", "{broken")).toEqual({ key: "approvals.action.change", vars: { area: "network" } });
    expect(act("DELETE", "/api/v1/power/wol/devices/3")).toEqual({ key: "approvals.action.deleteIn", vars: { area: "power" } });
    expect(act("POST", "/api/v1/files/mkdir", "[1]")).toEqual({ key: "approvals.action.change", vars: { area: "files" } });
    expect(act("POST", "/api/v1/apps/install")).toEqual({ key: "approvals.action.change", vars: { area: "apps" } });
    expect(act("POST", "/api/v1/apps/install", '{"storeId":"photos","env":[{"name":"COLOR","value":"[hidden]"}]}')).toEqual({ key: "approvals.action.install", vars: { app: "photos" } });
    expect(act("PUT", "/api/v1/files/text?[hidden]", "[hidden]")).toEqual({ key: "approvals.action.change", vars: { area: "files" } });
    expect(act("DELETE", "/api/v1/apps/%FF?deleteData=true&token=[hidden]")).toEqual({ key: "approvals.action.uninstallWithData", vars: { app: "%FF" } });
  });
});
