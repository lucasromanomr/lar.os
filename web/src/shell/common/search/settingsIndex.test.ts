import { describe, expect, it } from "vitest";
import { PAGES } from "@/apps/settings/pages";
import ptBR from "@/i18n/pt-BR.json";
import { SETTING_OPTIONS } from "./settingsIndex";

describe("SETTING_OPTIONS", () => {
  it("only names real Settings pages", () => {
    const ids = new Set(PAGES.map((page) => page.id));
    expect(Object.keys(SETTING_OPTIONS).filter((id) => !ids.has(id))).toEqual([]);
  });

  it("has every option label in Portuguese too", () => {
    const missing = Object.values(SETTING_OPTIONS).flat().filter((key) => !(key in ptBR));
    expect(missing).toEqual([]);
  });
});
