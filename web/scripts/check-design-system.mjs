import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parse } from "postcss";

const WEB = fileURLToPath(new URL("../", import.meta.url));
const TOKENS = "src/design/tokens/";
const TOKEN = /^--(?:space|radius|control)-[\w-]+$/;
const SPACING = /^(?:padding(?:-[\w-]+)?|margin(?:-[\w-]+)?|(?:(?:row|column)-)?gap)$/i;

function fixedSpacing(root) {
  const declarations = [];
  root.walkDecls(SPACING, (decl) => {
    const lengths = decl.value.matchAll(/(?<![\w.-])([+-]?(?:\d+(?:\.\d+)?|\.\d+))(?:px|r?em|pt|pc|cm|mm|in|q)\b/gi);
    if ([...lengths].some(([, number]) => Number(number) !== 0)) declarations.push(decl);
  });
  return declarations;
}

function fingerprint(decl) {
  const scopes = [];
  for (let node = decl.parent; node && node.type !== "root"; node = node.parent) {
    scopes.push(node.type === "atrule" ? `@${node.name} ${node.params}` : node.selector);
  }
  return JSON.stringify([scopes, decl.prop.toLowerCase(), decl.value]);
}

/** Finds new fixed-spacing declarations while allowing existing CSS to migrate gradually. */
export function newSpacingViolations(current, previous) {
  const remaining = new Map();
  for (const decl of fixedSpacing(previous)) {
    const key = fingerprint(decl);
    remaining.set(key, (remaining.get(key) ?? 0) + 1);
  }
  return fixedSpacing(current).filter((decl) => {
    const key = fingerprint(decl);
    const count = remaining.get(key) ?? 0;
    if (!count) return true;
    remaining.set(key, count - 1);
    return false;
  });
}

/** Checks token uses everywhere so deleting a token can fail even if its consumers are unchanged. */
export function missingTokenViolations(stylesheets) {
  const known = new Set();
  const uses = [];
  for (const [file, root] of stylesheets) {
    root.walkDecls((decl) => {
      if (file.startsWith(TOKENS) && TOKEN.test(decl.prop)) known.add(decl.prop);
      for (const [, name] of decl.value.matchAll(/\bvar\(\s*(--[\w-]+)/gi)) {
        if (TOKEN.test(name)) uses.push({ file, decl, name });
      }
    });
  }
  return uses.filter(({ name }) => !known.has(name));
}

function git(...args) {
  return execFileSync("git", args, { cwd: WEB, encoding: "utf8" });
}

function checkDesignSystem(baseRef) {
  const base = git("rev-parse", "--verify", "--end-of-options", `${baseRef}^{tree}`).trim();
  const prefix = git("rev-parse", "--show-prefix").trim();
  const previousFiles = new Set(git("ls-tree", "-r", "--name-only", "-z", base, "--", "src").split("\0"));
  const stylesheets = new Map();
  const violations = [];
  const paths = git("ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "src");
  for (const path of new Set(paths.split("\0"))) {
    if (!path.endsWith(".css") || !existsSync(join(WEB, path))) continue;
    const current = parse(readFileSync(join(WEB, path), "utf8"), { from: path });
    stylesheets.set(path, current);
    if (path.startsWith(TOKENS)) continue;
    const previous = parse(previousFiles.has(path) ? git("show", `${base}:${prefix}${path}`) : "", { from: path });
    for (const decl of newSpacingViolations(current, previous)) {
      violations.push(`${path}:${decl.source.start.line}: use a spacing token in ${decl.prop}: ${decl.value}`);
    }
  }
  for (const { file, decl, name } of missingTokenViolations(stylesheets)) {
    violations.push(`${file}:${decl.source.start.line}: undefined design token ${name}`);
  }
  if (violations.length) {
    process.stderr.write(`${violations.join("\n")}\n`);
    process.exitCode = 1;
  } else {
    process.stdout.write(`Design system checks passed (${stylesheets.size} stylesheets).\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  checkDesignSystem(process.argv[2] ?? "HEAD");
}
