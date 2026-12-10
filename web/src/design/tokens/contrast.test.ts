import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// Read from disk: the test runner turns CSS imports into empty modules.
const css = readFileSync(new URL("./color.css", import.meta.url), "utf8");

/** WCAG relative luminance of a `#rrggbb` colour. */
function luminance(hex: string): number {
  const channels = [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * (r ?? 0) + 0.7152 * (g ?? 0) + 0.0722 * (b ?? 0);
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
}

/** The value of `--name` in one CSS block (`:root {` or an accent selector). */
function token(block: string, name: string): string | undefined {
  return new RegExp(`--${name}: (#[0-9a-f]{6});`).exec(block)?.[1];
}

const base = /:root \{[^}]*--accent-fill[^}]*\}/.exec(css)?.[0] ?? "";
const accents = [...css.matchAll(/:root\[data-accent="(\w+)"\] \{([^}]*)\}/g)].map(([, name, body]) => ({
  name: name ?? "",
  body: body ?? "",
}));

describe("accent fill tokens", () => {
  const cases = [{ name: "blue", body: "" }, ...accents];

  it.each(cases)("$name keeps label-on-accent at 4.5:1 on the fill and its hover", ({ body }) => {
    const label = token(body, "label-on-accent") ?? token(base, "label-on-accent");
    const fill = token(body, "accent-fill") ?? token(base, "accent-fill");
    const hover = token(body, "accent-fill-hover") ?? token(base, "accent-fill-hover");
    expect(label && fill && hover).toBeTruthy();
    expect(contrast(label ?? "", fill ?? "")).toBeGreaterThanOrEqual(4.5);
    expect(contrast(label ?? "", hover ?? "")).toBeGreaterThanOrEqual(4.5);
  });

  it("covers every accent", () => {
    expect(accents.map((a) => a.name)).toEqual(["purple", "pink", "red", "orange", "yellow", "green", "graphite"]);
  });
});
