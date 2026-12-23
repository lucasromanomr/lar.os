import { describe, expect, it, vi } from "vitest";
import en from "./en.json";
import ptBR from "./pt-BR.json";
import { parseLanguagePreference, pickLocale, translate } from "./index";

describe("pickLocale", () => {
  it("maps every Portuguese variant to pt-BR", () => {
    expect(pickLocale("pt-BR")).toBe("pt-BR");
    expect(pickLocale("pt-PT")).toBe("pt-BR");
    expect(pickLocale("PT")).toBe("pt-BR");
  });

  it("falls back to English", () => {
    expect(pickLocale("en-US")).toBe("en");
    expect(pickLocale("de")).toBe("en");
    expect(pickLocale(undefined)).toBe("en");
  });
});

describe("translate", () => {
  it("uses the primary catalog first", () => {
    expect(translate({ hi: "Oi" }, { hi: "Hi" }, "hi")).toBe("Oi");
  });

  it("falls back to the fallback catalog, then to the key", () => {
    expect(translate({}, { hi: "Hi" }, "hi")).toBe("Hi");
    expect(translate({}, {}, "missing.key")).toBe("missing.key");
  });

  it("fills variables and leaves unknown ones untouched", () => {
    expect(translate({ x: "{n} of {total} ({other})" }, {}, "x", { n: 1, total: 4 })).toBe(
      "1 of 4 ({other})",
    );
  });
});

describe("catalogs", () => {
  it("pt-BR has every English key", () => {
    expect(Object.keys(ptBR).sort()).toEqual(Object.keys(en).sort());
  });

  it("explains approval masks and refused previews in both languages", () => {
    expect(en["approvals.hiddenValues"]).toBe("Some values are hidden.");
    expect(ptBR["approvals.hiddenValues"]).toBe("Alguns valores estão ocultos.");
    expect(en["errors.approvalNotPreviewable"]).toContain("cannot be previewed for approval");
    expect(ptBR["errors.approvalNotPreviewable"]).toContain("prévia desta solicitação para aprovação");
  });

  it("uses Brazilian Portuguese and still recognizes dynamic keys on entry", async () => {
    vi.stubGlobal("localStorage", { getItem: () => "pt-BR" });
    vi.resetModules();
    try {
      const { isMessageKey, locale, t } = await import("./index");
      expect(locale).toBe("pt-BR");
      expect(t("auth.signin.title")).toBe(ptBR["auth.signin.title"]);
      expect(isMessageKey("apps.store.cat.media")).toBe(true);
      expect(isMessageKey("missing.key")).toBe(false);
    } finally {
      vi.unstubAllGlobals();
      vi.resetModules();
    }
  });
});

describe("parseLanguagePreference", () => {
  it("accepts the two languages and falls back to auto", () => {
    expect(parseLanguagePreference("en")).toBe("en");
    expect(parseLanguagePreference("pt-BR")).toBe("pt-BR");
    expect(parseLanguagePreference("fr")).toBe("auto");
    expect(parseLanguagePreference(null)).toBe("auto");
  });
});
