import { describe, expect, it } from "vitest";
import { appUrl } from "./appUrl";

describe("appUrl", () => {
  it("uses the app's scheme, port and path on the UI's host", () => {
    expect(appUrl("http", 8096, "/", "lar.local")).toBe("http://lar.local:8096/");
    expect(appUrl("https", 8443, "/panel", "lar.local")).toBe("https://lar.local:8443/panel");
  });

  it("keeps a single slash before the path", () => {
    expect(appUrl("https", 8443, "//panel", "10.0.0.2")).toBe("https://10.0.0.2:8443/panel");
    expect(appUrl("http", 80, "admin", "10.0.0.2")).toBe("http://10.0.0.2:80/admin");
  });

  it("brackets IPv6 hosts and has no address without a web port", () => {
    expect(appUrl("http", 8080, "/", "fe80::1")).toBe("http://[fe80::1]:8080/");
    expect(appUrl("https", null, "/", "lar.local")).toBeNull();
  });
});
