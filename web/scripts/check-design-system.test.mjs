import { inspectSource, literalColor } from "./check-design-system-source.mjs";
import { parse } from "postcss";
import { expect, test } from "vitest";
import { cornerViolations, fixedSpacing, missingTokenViolations } from "./check-design-system.mjs";

test("rejects fixed spacing throughout the tree, including nested rules", () => {
  const current = parse(`.card { padding: 10px; margin: 0px auto; gap: var(--space-2); }
    @container (width > 300px) { .card { padding-inline: calc(var(--space-2) + .5rem); } }`);
  expect(fixedSpacing(current).map((decl) => decl.prop)).toEqual(["padding", "padding-inline"]);
});

test("requires the DS curve and radius together, preserving circles and inherited corners", () => {
  const root = parse(`
    .card { border-radius: var(--corner-md); corner-shape: squircle; }
    .card::before { border-radius: inherit; corner-shape: inherit; }
    .dot { border-radius: var(--radius-circle); }
    .sidebar { border-radius: 0 var(--corner-xl) var(--corner-xl) 0; corner-shape: squircle; }
    .pill { width: 20px; height: 8px; border-radius: var(--radius-circle); }
    .max { border-radius: var(--radius-full); }
    .wrong { border-radius: var(--corner-lg); }
    .raw { --sq-r: 12px; }
    .arc { border-end-end-radius: 8px; }
    .edge { border-radius: inherit; }`);
  expect(cornerViolations(root).map((decl) => decl.value)).toEqual(["var(--radius-circle)", "var(--radius-full)", "var(--corner-lg)", "12px", "8px", "inherit"]);
});

test("reserves the softer curve and its radius for the switch", () => {
  const file = "src/design/components/Toggle/Toggle.module.css";
  const track = parse(".toggle::before { border-radius: var(--corner-switch); corner-shape: var(--shape-switch); }");
  expect(cornerViolations(track, file)).toHaveLength(0);
  expect(cornerViolations(track, "src/apps/card.css")).toHaveLength(1);
  expect(cornerViolations(parse(`
    .a { border-radius: var(--corner-switch); corner-shape: squircle; }
    .b { border-radius: var(--corner-md); corner-shape: var(--shape-switch); }
    .c { border-radius: var(--corner-switch); corner-shape: superellipse(1.2); }
  `), file)).toHaveLength(3);
});

test("checks token references in older component CSS against the current token files", () => {
  const issues = missingTokenViolations(new Map([
    ["src/design/tokens/layout.css", parse(":root { --space-2: 8px; }")],
    ["src/shell/card.css", parse(".card { gap: var(--space-2); border-radius: var(--radius-small); }")],
  ]));
  expect(issues.map(({ file, name }) => [file, name])).toEqual([["src/shell/card.css", "--radius-small"]]);
});

test("finds invalid palette entries and token fallbacks, including application code", () => {
  const root = parse(".box { --private: var(--accent); color: var(--private); background: var(--unknown, var(--fill)); }");
  const source = inspectSource("src/apps/panel.tsx", 'const panel = <i style={{ color: "var(--label-missing)" }} />;');
  const issues = missingTokenViolations(new Map([
    ["src/design/tokens/color.css", parse(":root { --accent: red; --fill: blue; }")],
    ["src/apps/page.css", root],
    ["src/apps/unrelated.css", parse(".other { --unknown: transparent }")],
  ]), [source]);
  expect(issues.map((issue) => issue.name)).toEqual(["--unknown", "--label-missing"]);
});

test("rejects named, functional, gradient and fallback colors without matching URLs or tokens", () => {
  for (const value of ["#c0ffee", "red", "rebeccapurple", "oklch(70% .1 30)", "linear-gradient(black, transparent)", "var(--link, rgb(1 2 3))"]) {
    expect(literalColor("background", value)).toBe(true);
  }
  for (const value of ["var(--red)", "url(#abc)", "transparent", "currentColor", "color-mix(in srgb, var(--label), transparent)"]) {
    expect(literalColor("color", value)).toBe(false);
  }
});

test("checks static TSX props, direct imports and visible app fields", () => {
  const code = `
    import { Input } from "@/design/components/Input";
    const app = <><select/><textarea/><input/><input hidden/><input type="range"/>
      <i style={{ borderRadius: 12, paddingLeft: "4px", backgroundColor: "tomato" }} />
      <svg fill={dark ? "#888" : "var(--label)"} /> <Input label="#fff" /></>;`;
  const { issues } = inspectSource("src/apps/page.tsx", code);
  expect(issues).toHaveLength(8);
  expect(issues.join(" ")).toMatch(/public @\/design/);
  expect(issues.join(" ")).toMatch(/continuous corner/);
  expect(issues.join(" ")).toMatch(/spacing token/);
  expect(inspectSource("src/design/components/Input.tsx", "const field = <input />").issues).toEqual([]);
});
