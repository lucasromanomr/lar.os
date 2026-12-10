import { describe, expect, it } from "vitest";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { RouteDto } from "@/api/generated/RouteDto";
import { appOpenUrl, needsGatewayView } from "./appOpenUrl";

const server = { names: ["larpi", "larpi.local", "larpi.tail1.ts.net"], ips: ["192.168.8.181", "100.101.102.103"] };
const immich = { webScheme: "http" as const, id: "immich", webPort: 2283, webPath: "/photos" };
const route = (id: number, appId: string | null, enabled = true): RouteDto => ({ id, hostname: `r${id}.laros.lan`, target: "http://127.0.0.1:1", gate: true, appId, enabled });
const publication = (id: number, hostname: string, routeId: number | null): PublicationDto => ({ id, hostname, url: `https://${hostname}`, routeId, createdRoute: false, createdDnsRecord: true });
const gateway = {
  routes: [route(1, "immich"), route(2, "jellyfin")],
  publications: [publication(1, "laros.example.com", null), publication(2, "photos.example.com", 1)],
};
const page = (hostname: string, protocol = "http:") => ({ protocol, hostname });

describe("appOpenUrl", () => {
  it("opens the app's port on whatever host the page uses", () => {
    expect(appOpenUrl(immich, page("192.168.8.181"), null)).toBe("http://192.168.8.181:2283/photos");
    expect(appOpenUrl(immich, page("larpi.tail1.ts.net", "https:"), gateway)).toBe("http://larpi.tail1.ts.net:2283/photos");
    expect(appOpenUrl(immich, page("fd7a::1"), null)).toBe("http://[fd7a::1]:2283/photos");
  });

  it("opens the app's published name when the page came through a publication", () => {
    expect(appOpenUrl(immich, page("LarOS.example.com", "https:"), gateway)).toBe("https://photos.example.com/photos");
  });

  it("falls back to host and port when the app has no publication or its route is off", () => {
    const jellyfin = { webScheme: "http" as const, id: "jellyfin", webPort: 8096, webPath: "" };
    expect(appOpenUrl(jellyfin, page("laros.example.com", "https:"), gateway)).toBe("http://laros.example.com:8096/");
    const off = { ...gateway, routes: [route(1, "immich", false)] };
    expect(appOpenUrl(immich, page("laros.example.com", "https:"), off)).toBe("http://laros.example.com:2283/photos");
  });

  it("keeps the scheme the app's catalog entry gives on its own port", () => {
    expect(appOpenUrl({ ...immich, webScheme: "https" }, page("192.168.8.181"), null)).toBe("https://192.168.8.181:2283/photos");
  });

  it("ignores publications when the page is not on one", () => {
    expect(appOpenUrl(immich, page("pi.lan"), gateway)).toBe("http://pi.lan:2283/photos");
  });

  it("has no address for an app without a web page", () => {
    expect(appOpenUrl({ ...immich, webPort: null }, page("larpi.local"), gateway)).toBeNull();
  });
});

describe("needsGatewayView", () => {
  it("only for names the server does not know", () => {
    expect(needsGatewayView("laros.example.com", server)).toBe(true);
    expect(needsGatewayView("larpi.local", server)).toBe(false);
    expect(needsGatewayView("LARPI.TAIL1.TS.NET", server)).toBe(false);
    expect(needsGatewayView("192.168.8.181", server)).toBe(false);
    expect(needsGatewayView("10.0.0.9", server)).toBe(false);
    expect(needsGatewayView("[fd7a::1]", server)).toBe(false);
    expect(needsGatewayView("localhost", null)).toBe(false);
    expect(needsGatewayView("", null)).toBe(false);
  });
});
