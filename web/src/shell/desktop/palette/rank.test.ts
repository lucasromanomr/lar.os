import { describe, expect, it } from "vitest";
import { fold, matchScore, rank } from "./rank";

const items = [
  { title: "Monitor", keywords: ["cpu", "memory", "processes"] },
  { title: "Settings" },
  { title: "Aparência", keywords: ["tema", "cor"] },
  { title: "Dark appearance", keywords: ["theme"] },
];

describe("fold", () => {
  it("drops case and accents", () => {
    expect(fold("  Configurações ")).toBe("configuracoes");
  });
});

describe("matchScore", () => {
  it("prefers a title prefix over a word prefix over a substring over a keyword", () => {
    expect(matchScore({ title: "Monitor" }, "mon")).toBe(100);
    expect(matchScore({ title: "Dark appearance" }, "app")).toBe(80);
    expect(matchScore({ title: "Settings" }, "ttin")).toBe(60);
    expect(matchScore(items[0]!, "proc")).toBe(40);
  });

  it("matches several words spread over title and keywords", () => {
    expect(matchScore(items[3]!, "dark theme")).toBe(20);
    expect(matchScore(items[3]!, "dark files")).toBe(0);
  });

  it("matches everything for an empty query", () => {
    expect(matchScore({ title: "x" }, "  ")).toBe(1);
  });
});

describe("rank", () => {
  it("orders by score, keeps ties in place and limits the list", () => {
    expect(rank(items, "ap").map((i) => i.title)).toEqual(["Aparência", "Dark appearance"]);
    expect(rank(items, "aparencia").map((i) => i.title)).toEqual(["Aparência"]);
    expect(rank(items, "", 2)).toHaveLength(2);
    expect(rank(items, "zzz")).toEqual([]);
  });
});
