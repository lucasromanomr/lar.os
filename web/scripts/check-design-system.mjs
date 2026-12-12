import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parse } from "postcss";

import { inspectSource, literalColor, tokenUses } from "./check-design-system-source.mjs";

const WEB = fileURLToPath(new URL("../", import.meta.url));
const TOKENS = "src/design/tokens/";
// These are assigned by parent components and consumed by other CSS modules.
const INHERITED = new Set(["--sq-r", "--log-console-height", "--home-icon-edge", "--home-pad-left", "--home-pad-right", "--tile-size"]);
const TOKEN = /^--(?:space|radius|corner|control)-[\w-]+$/;
const SPACING = /^(?:padding(?:-[\w-]+)?|margin(?:-[\w-]+)?|(?:(?:row|column)-)?gap)$/i;

export function fixedSpacing(root) {
  const declarations = [];
  root.walkDecls(SPACING, (decl) => {
    const lengths = decl.value.matchAll(/(?<![\w.-])([+-]?(?:\d+(?:\.\d+)?|\.\d+))(?:px|r?em|pt|pc|cm|mm|in|q)\b/gi);
    if ([...lengths].some(([, number]) => Number(number) !== 0)) declarations.push(decl);
  });
  return declarations;
}

/** Only the switch track has a softer continuous curve around a circular thumb. */
export function cornerViolations(root, file) {
  const issues = [];
  root.walkDecls(/^(?:border(?:-[\w-]+)?-radius|--sq-r)$/i, (decl) => {
    const value = decl.value.trim();
    if (/^0(?:px)?$/.test(value)) return;
    if (decl.prop === "--sq-r") {
      if (!/^var\(--radius-[\w-]+\)$/.test(value) && value !== "calc(var(--size) * 0.225)") issues.push(decl);
      return;
    }
    if (value === "var(--radius-circle)") {
      const size = (prop) => decl.parent.nodes.findLast((node) => node.prop === prop)?.value;
      if (size("width") && size("height") && size("width") !== size("height")) issues.push(decl);
      return;
    }
    const shape = decl.parent.nodes.findLast((node) => node.prop === "corner-shape")?.value;
    if (value.includes("var(--corner-switch)")) {
      if (file !== "src/design/components/Toggle/Toggle.module.css"
        || value !== "var(--corner-switch)" || shape !== "var(--shape-switch)") issues.push(decl);
      return;
    }
    const radius = value.split(/\s+/).every((size) => /^(?:0|var\(--corner-[\w-]+\))$/.test(size))
      || /^calc\(var\(--sq-r(?:, (?:0px|var\(--radius-md\)))?\) \* var\(--sq-scale\)\)$/.test(value);
    if (value === "inherit" ? shape !== "inherit" : !radius || shape !== "squircle") issues.push(decl);
  });
  return issues;
}

/** Checks token uses everywhere so deleting a token can fail even if its consumers are unchanged. */
export function missingTokenViolations(stylesheets, sources = []) {
  const known = new Set();
  const local = new Map();
  const uses = [];
  for (const [file, root] of stylesheets) {
    const names = new Set();
    local.set(file, names);
    root.walkDecls((decl) => {
      if (decl.prop.startsWith("--")) {
        if (file.startsWith(TOKENS) || INHERITED.has(decl.prop)) known.add(decl.prop);
        else if (!TOKEN.test(decl.prop)) names.add(decl.prop);
      }
      for (const name of tokenUses(decl.value)) uses.push({ file, line: decl.source.start.line, name });
    });
  }
  for (const source of sources) {
    for (const name of source.definitions) if (!TOKEN.test(name)) known.add(name);
    uses.push(...source.uses);
  }
  return uses.filter(({ file, name }) => !known.has(name) && !local.get(file)?.has(name) && !name.startsWith("--radix-"));
}

function git(...args) {
  return execFileSync("git", args, { cwd: WEB, encoding: "utf8" });
}

function checkDesignSystem() {
  const stylesheets = new Map();
  const violations = [];
  const sources = [];
  const paths = git("ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "src");
  for (const path of new Set(paths.split("\0"))) {
    if (!path || !existsSync(join(WEB, path))) continue;
    if (/\.tsx?$/.test(path) && !/(?:\.test\.|\.d\.ts$|^src\/(?:test|api\/generated)\/)/.test(path) && !path.startsWith(TOKENS)) {
      const source = inspectSource(path, readFileSync(join(WEB, path), "utf8"));
      sources.push(source);
      violations.push(...source.issues);
    }
    if (!path.endsWith(".css")) continue;
    const current = parse(readFileSync(join(WEB, path), "utf8"), { from: path });
    stylesheets.set(path, current);
    if (path.startsWith(TOKENS)) continue;
    current.walkDecls((decl) => {
      if (literalColor(decl.prop, decl.value)) {
        violations.push(`${path}:${decl.source.start.line}: use a DS color token in ${decl.prop}: ${decl.value}`);
      }
    });
    for (const decl of cornerViolations(current, path)) {
      violations.push(`${path}:${decl.source.start.line}: pair the DS corner token with its continuous shape in ${decl.prop}: ${decl.value}`);
    }
    for (const decl of fixedSpacing(current)) {
      violations.push(`${path}:${decl.source.start.line}: use a spacing token in ${decl.prop}: ${decl.value}`);
    }
  }
  for (const { file, line, name } of missingTokenViolations(stylesheets, sources)) {
    violations.push(`${file}:${line}: undefined design token ${name}`);
  }
  if (violations.length) {
    process.stderr.write(`${violations.join("\n")}\n`);
    process.exitCode = 1;
  } else {
    process.stdout.write(`Design system checks passed (${stylesheets.size} stylesheets and ${sources.length} source files).\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  checkDesignSystem();
}
