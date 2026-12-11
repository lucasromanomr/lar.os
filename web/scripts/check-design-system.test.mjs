import { parse } from "postcss";
import { expect, test } from "vitest";
import { missingTokenViolations, newSpacingViolations } from "./check-design-system.mjs";

test("keeps existing spacing and rejects newly introduced fixed lengths in nested rules", () => {
  const old = parse(".card { padding: 10px; }");
  const current = parse(`.card { padding: 10px; margin: 0px auto; gap: var(--space-2); }
    @container (width > 300px) { .card { padding-inline: calc(var(--space-2) + .5rem); } }`);
  expect(newSpacingViolations(current, old).map((decl) => decl.prop)).toEqual(["padding-inline"]);
});

test("checks token references in older component CSS against the current token files", () => {
  const issues = missingTokenViolations(new Map([
    ["src/design/tokens/layout.css", parse(":root { --space-2: 8px; }")],
    ["src/shell/card.css", parse(".card { gap: var(--space-2); border-radius: var(--radius-small); }")],
  ]));
  expect(issues.map(({ file, name }) => [file, name])).toEqual([["src/shell/card.css", "--radius-small"]]);
});
