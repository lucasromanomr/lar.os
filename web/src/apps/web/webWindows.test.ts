// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { requestOpenApp } from "../openRequests";
import { checkFraming, knownFraming, mixedContent, openInWindow, resetWebWindows, webTarget, webWindowId } from "./webWindows";

const framing = vi.fn();
vi.mock("@/api/apps", () => ({ appsApi: { framing: (id: string) => framing(id) } }));
vi.mock("../openRequests", () => ({ requestOpenApp: vi.fn() }));

const app = { id: "movies", name: "Movies", icon: null };

describe("page windows", () => {
  beforeEach(() => {
    resetWebWindows();
    framing.mockReset();
    vi.mocked(requestOpenApp).mockClear();
    vi.spyOn(window, "open").mockReturnValue(null);
  });
  afterEach(() => vi.restoreAllMocks());

  it("opens a window for the page and remembers what it shows", () => {
    framing.mockResolvedValue({ framing: "allowed" });
    openInWindow(app, "http://pi:8096/");
    expect(requestOpenApp).toHaveBeenCalledWith("web:movies");
    expect(webTarget(webWindowId("movies"))).toEqual({ appId: "movies", name: "Movies", url: "http://pi:8096/", icon: null });
    expect(webTarget("files")).toBeUndefined();
  });

  it("goes straight to a new tab once the page is known to refuse frames", async () => {
    framing.mockResolvedValue({ framing: "blocked" });
    await checkFraming("movies");
    expect(knownFraming("movies")).toBe("blocked");
    openInWindow(app, "http://pi:8096/");
    expect(window.open).toHaveBeenCalledWith("http://pi:8096/", "_blank", "noopener,noreferrer");
    expect(requestOpenApp).not.toHaveBeenCalled();
  });

  it("asks the server at most once a minute, and treats a failure as unreachable", async () => {
    framing.mockRejectedValue(new Error("down"));
    expect(await checkFraming("movies", 0)).toBe("unreachable");
    await checkFraming("movies", 30_000);
    expect(framing).toHaveBeenCalledTimes(1);
    await checkFraming("movies", 61_000);
    expect(framing).toHaveBeenCalledTimes(2);
  });

  it("knows an http page can't be framed by an https LarOS", () => {
    expect(mixedContent("http://pi:8096/", "https:")).toBe(true);
    expect(mixedContent("https://pi:8096/", "https:")).toBe(false);
    expect(mixedContent("http://pi:8096/", "http:")).toBe(false);
  });
});
