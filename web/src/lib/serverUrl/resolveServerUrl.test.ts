import { describe, expect, it } from "vitest";
import { hostKey, isServerHost, resolveServerUrl, urlHost } from "./resolveServerUrl";

const server = {
  names: ["larpi", "larpi.local", "larpi.tail1234.ts.net"],
  ips: ["192.168.8.181", "100.101.102.103", "fd7a:115c:a1e0::1"],
};
const at = (hostname: string, protocol = "http:") => ({ protocol, hostname });

describe("resolveServerUrl", () => {
  it("opens a LAN IP link through the Tailscale IP the page uses", () => {
    expect(resolveServerUrl("http://192.168.8.181:8123", server, at("100.101.102.103"))).toBe("http://100.101.102.103:8123");
  });

  it("opens it through the MagicDNS name, keeping scheme, port, path, query and fragment", () => {
    const url = "https://192.168.8.181:8443/admin/index.html?tab=2#top";
    expect(resolveServerUrl(url, server, at("larpi.tail1234.ts.net", "https:"))).toBe("https://larpi.tail1234.ts.net:8443/admin/index.html?tab=2#top");
  });

  it("opens it through .local and any other name too", () => {
    expect(resolveServerUrl("http://192.168.8.181:8096/web/", server, at("larpi.local"))).toBe("http://larpi.local:8096/web/");
    expect(resolveServerUrl("http://larpi:9000", server, at("home.example.com"))).toBe("http://home.example.com:9000");
  });

  it("matches names case-insensitively and ignores a trailing dot", () => {
    expect(resolveServerUrl("http://LarPi.Local.:8080/", server, at("192.168.8.181"))).toBe("http://192.168.8.181:8080/");
  });

  it("handles IPv6 on either side", () => {
    expect(resolveServerUrl("http://[FD7A:115C:A1E0:0::1]:8123/", server, at("192.168.8.181"))).toBe("http://192.168.8.181:8123/");
    expect(resolveServerUrl("http://192.168.8.181:8123/", server, at("fd7a:115c:a1e0::1"))).toBe("http://[fd7a:115c:a1e0::1]:8123/");
    expect(resolveServerUrl("http://192.168.8.181:8123/", server, at("[fd7a:115c:a1e0::1]"))).toBe("http://[fd7a:115c:a1e0::1]:8123/");
  });

  it("leaves the router and outside sites untouched", () => {
    expect(resolveServerUrl("http://192.168.8.1", server, at("100.101.102.103"))).toBe("http://192.168.8.1");
    expect(resolveServerUrl("https://example.com/larpi", server, at("100.101.102.103"))).toBe("https://example.com/larpi");
    expect(resolveServerUrl("http://192.168.8.18:80", server, at("100.101.102.103"))).toBe("http://192.168.8.18:80");
  });

  it("sends links saved with localhost or a loopback IP to the current host, even before the list loads", () => {
    expect(resolveServerUrl("http://localhost:3001/x", null, at("100.101.102.103"))).toBe("http://100.101.102.103:3001/x");
    expect(resolveServerUrl("http://127.0.0.1:8080", null, at("larpi.local"))).toBe("http://larpi.local:8080");
    expect(resolveServerUrl("http://[::1]:8080", server, at("larpi.local"))).toBe("http://larpi.local:8080");
  });

  it("without the list, a LAN IP link is left as saved", () => {
    expect(resolveServerUrl("http://192.168.8.181:8123", null, at("100.101.102.103"))).toBe("http://192.168.8.181:8123");
  });

  it("leaves addresses it cannot read alone", () => {
    expect(resolveServerUrl("not a url", server, at("x"))).toBe("not a url");
    expect(resolveServerUrl("mailto:me@larpi", server, at("x"))).toBe("mailto:me@larpi");
    expect(resolveServerUrl("http://192.168.8.181", server, at(""))).toBe("http://192.168.8.181");
  });
});

describe("helpers", () => {
  it("hostKey normalises case, brackets, trailing dots and IPv6 spelling", () => {
    expect(hostKey("[FD7A:0:0::1]")).toBe("fd7a::1");
    expect(hostKey("Pi.Local.")).toBe("pi.local");
  });

  it("isServerHost knows names, IPs and loopback only", () => {
    expect(isServerHost("100.101.102.103", server)).toBe(true);
    expect(isServerHost("127.0.0.2", server)).toBe(true);
    expect(isServerHost("192.168.8.1", server)).toBe(false);
    expect(isServerHost("", server)).toBe(false);
  });

  it("urlHost brackets bare IPv6 only", () => {
    expect(urlHost("fd7a::1")).toBe("[fd7a::1]");
    expect(urlHost("[fd7a::1]")).toBe("[fd7a::1]");
    expect(urlHost("larpi.local")).toBe("larpi.local");
  });
});
