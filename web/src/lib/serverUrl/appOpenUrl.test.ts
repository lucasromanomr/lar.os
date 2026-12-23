import { describe, expect, it } from "vitest";
import { appOpenUrl } from "./appOpenUrl";

const app = { id: "photos", webScheme: "http" as const, webPort: 2283, webPath: "/photos" };
const page = (hostname: string, protocol = "http:") => ({ hostname, protocol });

describe("appOpenUrl", () => {
  it.each([
    ["192.168.8.181", "http://192.168.8.181:2283/photos"],
    ["larpi.tail1.ts.net", "http://larpi.tail1.ts.net:2283/photos"],
    ["fd7a::1", "http://[fd7a::1]:2283/photos"],
  ])("keeps the direct app port on %s", (host, expected) => {
    expect(appOpenUrl(app, page(host, "https:"))).toBe(expected);
  });

  it("keeps the app's HTTPS scheme for direct access", () => {
    expect(appOpenUrl({ ...app, webScheme: "https" }, page("larpi.local"))).toBe("https://larpi.local:2283/photos");
    expect(appOpenUrl({ ...app, webPort: null }, page("larpi.local"))).toBeNull();
  });

  it.each(["automatic", "publication"] as const)("uses publicHost for a %s route", (publicAccess) => {
    expect(appOpenUrl({ ...app, publicAccess, publicHost: "photos.example.com" }, page("laros.example.com", "https:")))
      .toBe("https://photos.example.com/photos");
  });

  it("does not guess a direct port on a public LarOS name", () => {
    expect(appOpenUrl({ ...app, publicAccess: "unavailable", publicHost: null }, page("laros.example.com", "https:"))).toBeNull();
  });
});
