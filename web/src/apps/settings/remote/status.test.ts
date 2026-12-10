import { describe, expect, it } from "vitest";
import { authKeyError, certificateView, daysLeft, exposurePortError, normalizeHostname, tailscaleView } from "./status";

describe("remote access rules", () => {
  it("offers the next step for each Tailscale state", () => {
    expect(tailscaleView("notInstalled").action).toBe("install");
    expect(tailscaleView("serviceDown").action).toBe("startService");
    expect(tailscaleView("needsLogin").action).toBe("connect");
    expect(tailscaleView("running").action).toBe("disconnect");
    expect(tailscaleView("missingTun").action).toBeNull();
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
