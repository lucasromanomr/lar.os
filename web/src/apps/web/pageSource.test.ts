import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetFramings } from "./framing";
import { knownSource, pageSource, proxiedUrl, resetPageSources } from "./pageSource";

const framing = vi.fn();
const frame = vi.fn();
vi.mock("@/api/apps", () => ({
  appsApi: { framing: (id: string) => framing(id), frame: (id: string, secure: boolean) => frame(id, secure) },
}));

const https = { protocol: "https:", hostname: "pi.local" };
const http = { protocol: "http:", hostname: "pi.local" };
const check = vi.fn();

describe("page source", () => {
  beforeEach(() => {
    resetPageSources();
    resetFramings();
    framing.mockReset().mockResolvedValue({ framing: "allowed" });
    frame.mockReset();
    check.mockReset();
    vi.stubGlobal("fetch", check);
  });
  afterEach(() => vi.unstubAllGlobals());

  it("keeps the path on the frame listener of the same host", () => {
    expect(proxiedUrl("http://pi.local:8096/web/?a=1#x", 41000, https)).toBe("https://pi.local:41000/web/?a=1#x");
    expect(proxiedUrl("http://other:8096/", 41000, https)).toBeNull();
    expect(proxiedUrl("http://[::1]:8096/", 41000, { protocol: "http:", hostname: "[::1]" })).toBeNull();
    expect(proxiedUrl("not a url", 41000, https)).toBeNull();
  });

  it("frames the app through LarOS's listener when it answers", async () => {
    frame.mockResolvedValue({ port: 41000 });
    check.mockResolvedValue({ status: 204 });
    const source = await pageSource("movies", "http://pi.local:8096/web/", 0, https);
    expect(source).toEqual({ kind: "frame", src: "https://pi.local:41000/web/" });
    expect(frame).toHaveBeenCalledWith("movies", true);
    expect(check.mock.calls[0]?.[0]).toBe("https://pi.local:41000/.lar/frame-check");
    expect(knownSource("movies", "http://pi.local:8096/web/", 0)).toEqual(source);
  });

  it("falls back to the app's own address when the listener doesn't answer", async () => {
    frame.mockResolvedValue({ port: 41000 });
    check.mockRejectedValue(new TypeError("failed"));
    expect(await pageSource("movies", "http://pi.local:8096/", 0, http)).toEqual({ kind: "frame", src: "http://pi.local:8096/" });
  });

  it("offers a tab for mixed content or a page that refuses frames", async () => {
    frame.mockResolvedValue({ port: null });
    expect(await pageSource("movies", "http://pi.local:8096/", 0, https)).toEqual({ kind: "tab" });
    framing.mockResolvedValue({ framing: "blocked" });
    expect(await pageSource("dns", "https://pi.local:3000/", 0, https)).toEqual({ kind: "tab" });
  });

  it("keeps distinct paths and fragments when a shortcut shares an app listener", async () => {
    frame.mockResolvedValue({ port: 41000 });
    check.mockResolvedValue({ status: 204 });
    const first = "http://pi.local:8096/a";
    const second = "http://pi.local:8096/b?q=1#sec";
    await pageSource("movies", first, 0, https);
    expect(knownSource("movies", second, 5)).toBeUndefined();
    expect(await pageSource("movies", second, 10, https)).toEqual({ kind: "frame", src: "https://pi.local:41000/b?q=1#sec" });
    expect(knownSource("movies", second, 60_011)).toBeUndefined();
  });

  it("asks again after a minute only", async () => {
    frame.mockRejectedValue(new Error("down"));
    await pageSource("movies", "http://pi.local:8096/", 0, http);
    await pageSource("movies", "http://pi.local:8096/", 30_000, http);
    expect(frame).toHaveBeenCalledTimes(1);
    await pageSource("movies", "http://pi.local:8096/", 61_000, http);
    expect(frame).toHaveBeenCalledTimes(2);
  });
});

describe("public app windows", () => {
  beforeEach(() => {
    resetPageSources();
    resetFramings();
    frame.mockReset();
    framing.mockReset().mockResolvedValue({ framing: "allowed" });
  });
  it("frames an automatic HTTPS address without asking for a listener or framing check", async () => {
    const url = "https://movies-laros.example.com/web?q=1";
    expect(await pageSource("movies", url, 0, { protocol: "https:", hostname: "laros.example.com" }, "automatic"))
      .toEqual({ kind: "frame", src: url });
    expect(frame).not.toHaveBeenCalled();
    expect(framing).not.toHaveBeenCalled();
  });

  it("checks explicit publications and falls back to a tab, never a listener", async () => {
    const url = "https://published.example.com/";
    framing.mockResolvedValue({ framing: "blocked" });
    const page = { protocol: "https:", hostname: "laros.example.com" };
    expect(await pageSource("movies", url, 0, page, "publication")).toEqual({ kind: "tab" });
    expect(await pageSource("movies", url, 0, page, "automatic")).toEqual({ kind: "frame", src: url });
    expect(await pageSource("movies", "http://published.example.com/", 0, page, "publication")).toEqual({ kind: "tab" });
    expect(frame).not.toHaveBeenCalled();
    expect(framing).toHaveBeenCalledTimes(1);
  });
});
