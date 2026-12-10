import { describe, expect, it } from "vitest";
import { DEFAULT_OPTIONS, optionProblem, shareUrl, toRequest } from "./shareOptions";

describe("share options", () => {
  it("builds the create body", () => {
    expect(toRequest("Photos", DEFAULT_OPTIONS)).toEqual({ path: "Photos", expiresInSeconds: 604_800 });
    expect(toRequest("a.txt", { expiry: "never", password: "longenough", maxDownloads: "3" })).toEqual({
      path: "a.txt",
      expiresInSeconds: null,
      password: "longenough",
      maxDownloads: 3,
    });
  });

  it("checks password and limit like the server", () => {
    expect(optionProblem(DEFAULT_OPTIONS)).toBeNull();
    expect(optionProblem({ ...DEFAULT_OPTIONS, password: "short" })).toBe("password");
    // Four emoji are eight UTF-16 units but four characters to the server.
    expect(optionProblem({ ...DEFAULT_OPTIONS, password: "😀😀😀😀" })).toBe("password");
    expect(optionProblem({ ...DEFAULT_OPTIONS, password: "😀😀😀😀😀😀😀😀" })).toBeNull();
    expect(optionProblem({ ...DEFAULT_OPTIONS, maxDownloads: "0" })).toBe("downloads");
    expect(optionProblem({ ...DEFAULT_OPTIONS, maxDownloads: "1.5" })).toBe("downloads");
    expect(optionProblem({ ...DEFAULT_OPTIONS, maxDownloads: "1000001" })).toBe("downloads");
    expect(optionProblem({ ...DEFAULT_OPTIONS, maxDownloads: "10" })).toBeNull();
  });

  it("makes an absolute URL on this server", () => {
    expect(shareUrl("/s/abc", "https://lar.local:3000")).toBe("https://lar.local:3000/s/abc");
  });
});
