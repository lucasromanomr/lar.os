// Writes web/src/design/icons/packs/<id>.json (and samples.json, a few icons of each): for each icon set in packs.mjs, the SVG body of
// every catalog icon (catalog.ts), picked by the names in concepts.mjs. Run after adding an icon
// to the catalog: `npm run icons:packs`. Fails when a set has no match for an icon.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { CONCEPTS } from "./concepts.mjs";
import { PACKS } from "./packs.mjs";

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const catalog = fs.readFileSync(path.join(web, "src/design/icons/catalog.ts"), "utf8");
const names = [...catalog.matchAll(/export const (\w+) = glyph\("/g)].map((m) => m[1]);
const outDir = path.join(web, "src/design/icons/packs");
fs.mkdirSync(outDir, { recursive: true });

/** The body of `name` in `set`, following a plain alias; null when missing or transformed. */
function body(set, name) {
  const icon = set.icons[name];
  if (icon) {
    // A few sets mix grids (Fluent: 20 and 24 px); scale an icon drawn on another grid to the set's.
    const grid = icon.height ?? set.height ?? 16;
    const size = set.height ?? 16;
    return grid === size ? icon.body : `<g transform="scale(${+(size / grid).toFixed(5)})">${icon.body}</g>`;
  }
  const alias = set.aliases?.[name];
  if (!alias || alias.rotate || alias.hFlip || alias.vFlip) return null;
  return body(set, alias.parent);
}

// The few icons Settings shows on each pack's card, so the picker never loads whole packs.
const SAMPLE = ["Folder", "Music", "Settings", "Camera"];
const samples = {};
let failed = false;
for (const pack of PACKS) {
  const set = JSON.parse(fs.readFileSync(path.join(web, `node_modules/@iconify-json/${pack.set}/icons.json`), "utf8"));
  const icons = {};
  for (const name of names) {
    const candidates = pack.overrides[name] ? [pack.overrides[name]] : (CONCEPTS[name] ?? []);
    const found = candidates.flatMap((c) => pack.suffixes.map((s) => body(set, c + s))).find(Boolean);
    if (!found) {
      console.error(`${pack.id}: no icon for ${name}`);
      failed = true;
      continue;
    }
    // Stroke sets draw with the component's strokeWidth, so their own width goes.
    icons[name] = pack.stroke ? found.replace(/\s*stroke-width="[^"]*"/g, "") : found;
  }
  const size = set.height ?? 16;
  const data = { size, stroke: pack.stroke, icons };
  fs.writeFileSync(path.join(outDir, `${pack.id}.json`), `${JSON.stringify(data)}\n`);
  samples[pack.id] = { size, stroke: pack.stroke, icons: Object.fromEntries(SAMPLE.map((n) => [n, icons[n]])) };
  process.stdout.write(`${pack.id}: ${Object.keys(icons).length} icons, ${size}px grid\n`);
}
fs.writeFileSync(path.join(outDir, "samples.json"), `${JSON.stringify(samples)}\n`);
if (failed) process.exit(1);
