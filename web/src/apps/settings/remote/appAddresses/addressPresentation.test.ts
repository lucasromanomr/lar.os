import { describe, expect, it } from "vitest";
import en from "@/i18n/en.json";
import pt from "@/i18n/pt-BR.json";
import { addressOpenUrl, addressSuffix, canName, memberAddress, typedName } from "./addressPresentation";
import { addressConnectionErrorKey } from "./addressErrors";

import { fixture } from "./testAddressFixture";

describe("address presentation", () => {
  it("uses the configured suffix even if no managed app has a name", () => {
    expect(addressSuffix({ zone: "home.example.com" })).toBe(".home.example.com");
    expect(addressSuffix({ zone: null })).toBeNull();
    expect(typedName(" TV ")).toBe("tv");
  });

  it("offers correction for conflicts and ignored names only under management", () => {
    expect(canName({ ...fixture, state: "off", reason: "conflict" })).toBe(true);
    expect(canName({ ...fixture, state: "off", reason: "disabled", ignoredLabel: "home" })).toBe(true);
    expect(canName({ ...fixture, state: "off", reason: "featureOff", ignoredLabel: "home" })).toBe(false);
    for (const state of ["published", "noWebPage", "httpsOnly"] as const) {
      expect(canName({ ...fixture, state })).toBe(false);
    }
  });

  it("uses the app page from the inventory without changing the public host", () => {
    expect(addressOpenUrl("https://tv.example.com", "/watch")).toBe("https://tv.example.com/watch");
    expect(addressOpenUrl("https://tv.example.com", "admin")).toBe("https://tv.example.com/admin");
    expect(addressOpenUrl("https://tv.example.com")).toBe("https://tv.example.com");
  });

  it("does not invent a public address for a member", () => {
    const app = { id: "notes", name: "Notes", icon: null, publicHost: null };
    expect(memberAddress(app)).toBeNull();
    expect(memberAddress({ ...app, publicHost: "tv.example.com", publicAccess: "publication" })?.state).toBe("published");
  });

  it("has the same address messages and substitutions in both languages", () => {
    const keys = (catalog: typeof en | typeof pt) => Object.keys(catalog)
      .filter((key) => key.startsWith("appAddresses.") || /^errors\.appAddress(?:es)?[A-Z]/.test(key)).sort();
    expect(keys(pt)).toEqual(keys(en));
    for (const key of keys(en) as (keyof typeof en & keyof typeof pt)[]) {
      expect(pt[key].match(/\{\w+\}/g)).toEqual(en[key].match(/\{\w+\}/g));
      expect(pt[key].length).toBeGreaterThan(0);
      for (const text of [en[key], pt[key]]) {
        expect(text).not.toMatch(/\b(?:zonas?|zones?|token|ingress|wildcard|curinga)\b/i);
      }
    }
  });

  it("asks for a Cloudflare connection first and gives connection errors in both languages", () => {
    expect(en["appAddresses.needsCredentials"]).toBe("Connect to Cloudflare first.");
    expect(pt["appAddresses.needsCredentials"]).toBe("Conecte à Cloudflare primeiro.");
    expect(en["appAddresses.zone"]).toBe("Cloudflare domain");
    expect(pt["appAddresses.zone"]).toBe("Domínio na Cloudflare");
    expect(addressConnectionErrorKey("cloudflare_token_missing", "apiKey")).toBe("appAddresses.needsCredentials");
    for (const code of ["cloudflare_token_permission", "cloudflare_token_refused", "cloudflare_dns_permission",
      "cloudflare_tunnel_permission", "cloudflare_no_account", "cloudflare_tunnel_unreadable"]) {
      for (const credential of ["none", "apiKey", "oauth"] as const) {
        const key = addressConnectionErrorKey(code, credential);
        expect(key).toBeDefined();
        if (!key) continue;
        expect(en[key]).not.toMatch(/\b(?:zone|token)\b/i);
        expect(pt[key]).not.toMatch(/\b(?:zona|token)\b/i);
      }
    }
  });
});
