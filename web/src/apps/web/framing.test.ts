import { beforeEach, describe, expect, it, vi } from "vitest";
import { checkFraming, mixedContent, resetFramings } from "./framing";

const framing = vi.fn();
vi.mock("@/api/apps", () => ({ appsApi: { framing: (id: string) => framing(id) } }));

describe("framing", () => {
  beforeEach(() => {
    resetFramings();
    framing.mockReset();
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
