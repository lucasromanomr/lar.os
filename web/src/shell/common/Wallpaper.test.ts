import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// The bug this guards against only shows on a real iPhone or iPad (a bare band under the status
// bar when iOS lays fixed layers out below it), so the test pins the rule that prevents it.
const css = readFileSync(new URL("./Wallpaper.module.css", import.meta.url), "utf8");
const rule = /\.wallpaper\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";

describe("wallpaper layer", () => {
  it("is fixed and reaches past every edge, under the status bar and the home indicator", () => {
    expect(rule).toMatch(/position:\s*fixed/);
    expect(rule).toMatch(/inset:\s*calc\(-1 \* var\(--overscan-y\)\) calc\(-1 \* var\(--overscan-x\)\)/);
    expect(rule).toMatch(/--overscan-y:\s*calc\(max\(var\(--safe-top\), var\(--safe-bottom\)\) \+ \d+px\)/);
  });
});
