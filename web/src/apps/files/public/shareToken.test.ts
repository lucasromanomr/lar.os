import { describe, expect, it } from "vitest";
import { shareTokenFrom } from "./shareToken";

const TOKEN = "AbC_def-0123456789abcdefghijABCDEFGHIJ_-xyz";

describe("shareTokenFrom", () => {
  it("reads the token of a share page", () => {
    expect(shareTokenFrom(`/s/${TOKEN}`)).toBe(TOKEN);
    expect(shareTokenFrom(`/s/${TOKEN}/`)).toBe(TOKEN);
  });

  it("ignores every other path", () => {
    expect(shareTokenFrom("/")).toBeNull();
    expect(shareTokenFrom("/s/")).toBeNull();
    expect(shareTokenFrom("/s/short")).toBeNull();
    expect(shareTokenFrom(`/s/${TOKEN}/extra`)).toBeNull();
    expect(shareTokenFrom(`/x/${TOKEN}`)).toBeNull();
    expect(shareTokenFrom("/s/abc%2F..%2Fdefghijklmnop")).toBeNull();
  });
});
