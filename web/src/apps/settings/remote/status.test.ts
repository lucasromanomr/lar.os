import { describe, expect, it } from "vitest";
import {
  authKeyError, certificateView, daysLeft, exposurePortError, normalizeHostname, tailscaleView, turnOffWarnings, viaTailscale,
} from "./status";

describe("remote access rules", () => {
  it("offers the next step for each Tailscale state", () => {
    expect(tailscaleView("notInstalled").action).toBe("install");
    expect(tailscaleView("serviceDown").action).toBe("startService");
    expect(tailscaleView("needsLogin").action).toBe("connect");
    expect(tailscaleView("running").action).toBe("turnOff");
    expect(tailscaleView("stopped").action).toBe("resume");
    expect(tailscaleView("missingTun").action).toBeNull();
  });

  it("signs in again with one tap only when a key is kept", () => {
    expect(tailscaleView("needsLogin", true).action).toBe("resume");
    expect(tailscaleView("needsLogin", false).action).toBe("connect");
  });

  it("knows when the page came through Tailscale", () => {
    for (const host of ["laros.tail1234.ts.net", "100.101.102.103", "100.64.0.1", "[fd7a:115c:a1e0::1]"]) {
      expect(viaTailscale(host)).toBe(true);
    }
    for (const host of ["laros.local", "192.168.8.181", "100.128.0.1", "100.63.0.1", "example.com"]) {
      expect(viaTailscale(host)).toBe(false);
    }
  });

  it("warns about what stops when Tailscale goes off", () => {
    expect(turnOffWarnings({ activeExposures: 0, viaTailscale: false })).toEqual([]);
    expect(turnOffWarnings({ activeExposures: 2, viaTailscale: true })).toEqual([
      "settings.remote.tailscale.offHere", "settings.remote.tailscale.offExposures",
    ]);
  });

  it("shows a missing certificate as none", () => {
    expect(certificateView(undefined).label).toBe("settings.remote.cert.none");
  });

  it("counts whole days left", () => {
    const now = new Date("2026-12-10T12:00:00Z");
    expect(daysLeft("2026-12-20T13:00:00Z", now)).toBe(10);
    expect(daysLeft("2026-12-09T12:00:00Z", now)).toBe(-1);
  });

  it("accepts only public DNS names", () => {
    expect(normalizeHostname(" Home.Example.com. ")).toBe("home.example.com");
    for (const bad of ["localhost", "a..b", "-a.com", "a b.com", "http://a.com", ""]) {
      expect(normalizeHostname(bad)).toBeNull();
    }
  });

  it("keeps 443 for LarOS and Funnel on its two ports", () => {
    expect(exposurePortError("tailnet", 8080)).toBeNull();
    expect(exposurePortError("tailnet", 443)).toBe("settings.remote.expose.port443");
    expect(exposurePortError("tailnet", 80)).toBe("settings.remote.expose.portRange");
    expect(exposurePortError("funnel", 8443)).toBeNull();
    expect(exposurePortError("funnel", 8080)).toBe("settings.remote.expose.funnelPorts");
  });

  it("checks an auth key only when one is given", () => {
    expect(authKeyError("")).toBeNull();
    expect(authKeyError(" tskey-auth-kAbc123CNTRL-xyz ")).toBeNull();
    expect(authKeyError("abc")).toBe("settings.remote.tailscale.authKeyInvalid");
    expect(authKeyError("tskey-a b")).toBe("settings.remote.tailscale.authKeyInvalid");
  });
});
