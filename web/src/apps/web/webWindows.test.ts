// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { requestOpenApp } from "../openRequests";
import { knownSource, pageSource } from "./pageSource";
import { openInWindow, resetWebWindows, webTarget, webWindowId } from "./webWindows";

const framing = vi.fn();
vi.mock("@/api/apps", () => ({
  appsApi: { framing: (id: string) => framing(id), frame: () => Promise.resolve({ port: null }) },
}));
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

  it("preserves an explicit window request after a known refusal", async () => {
    framing.mockResolvedValue({ framing: "blocked" });
    await pageSource("movies", "http://pi:8096/");
    expect(knownSource("movies", "http://pi:8096/")).toEqual({ kind: "tab" });
    openInWindow(app, "http://pi:8096/");
    expect(window.open).not.toHaveBeenCalled();
    expect(requestOpenApp).toHaveBeenCalledWith("web:movies");
  });
});
