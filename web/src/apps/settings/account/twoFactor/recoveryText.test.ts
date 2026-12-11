import { describe, expect, it } from "vitest";
import { codesAsText, groupSecret } from "./recoveryText";

describe("recoveryText", () => {
  it("groups the key by four", () => {
    expect(groupSecret("ABCDEFGHIJ")).toBe("ABCD EFGH IJ");
    expect(groupSecret("ABCD")).toBe("ABCD");
  });

  it("writes one code per line", () => {
    expect(codesAsText("LarOS", ["aaaaa-bbbbb", "ccccc-ddddd"])).toBe("LarOS\n\naaaaa-bbbbb\nccccc-ddddd\n");
  });
});
