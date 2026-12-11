import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import * as catalog from "./catalog";
import type { IconPackData } from "./packStore";

const dir = new URL("./packs/", import.meta.url);
const packs = readdirSync(dir).filter((f) => f.endsWith(".json") && f !== "samples.json");
const names = Object.keys(catalog).sort();

describe("generated icon packs", () => {
  it("are all there", () => {
    expect(packs.sort()).toEqual(["fluent.json", "lucide.json", "material.json", "mingcute.json", "phosphor.json", "tabler.json"]);
  });

  it.each(packs)("%s draws every catalog icon (run npm run icons:packs after adding one)", (file) => {
    const pack = JSON.parse(readFileSync(new URL(file, dir), "utf8")) as IconPackData;
    expect(Object.keys(pack.icons).sort()).toEqual(names);
    for (const body of Object.values(pack.icons)) expect(body).not.toMatch(/<script|on\w+=/i);
  });
});
