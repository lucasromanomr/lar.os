import { Activity } from "@/design/icons";
import { describe, expect, it } from "vitest";
import type { AppManifest } from "@/apps/types";
import { filterApps } from "./filterApps";

const app = (id: string): AppManifest => ({ id, titleKey: "apps.about", icon: Activity, tone: "blue", window: { width: 1, height: 1 }, Component: () => null });
const titles: Record<string, string> = { a: "Configurações", b: "Monitor" };

describe("filterApps", () => {
  it("matches without case or accents", () => {
    expect(filterApps([app("a"), app("b")], "CONFIGURACOES", (x) => titles[x.id] ?? "").map((x) => x.id)).toEqual(["a"]);
  });

  it("returns everything for an empty query", () => {
    expect(filterApps([app("a"), app("b")], "  ", () => "")).toHaveLength(2);
  });
});
