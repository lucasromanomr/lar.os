import { describe, expect, it } from "vitest";
import { initials, shownName } from "./profileText";

describe("shownName", () => {
  it("prefers the display name", () => {
    expect(shownName({ username: "lucas", displayName: "Lucas Romano" })).toBe("Lucas Romano");
    expect(shownName({ username: "lucas", displayName: null })).toBe("lucas");
    expect(shownName({ username: "lucas", displayName: "  " })).toBe("lucas");
  });
});

describe("initials", () => {
  it("takes first and last word, or two letters of one word", () => {
    expect(initials("Lucas Romano")).toBe("LR");
    expect(initials("Ana Maria de Souza")).toBe("AS");
    expect(initials("lucas")).toBe("LU");
    expect(initials("joão.silva")).toBe("JS");
    expect(initials("Élise")).toBe("ÉL");
    expect(initials("")).toBe("?");
  });
});
