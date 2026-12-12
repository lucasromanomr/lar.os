import { describe, expect, it } from "vitest";
import { matchingApp, webAddress } from "./destinations";

const page = { hostname: "pi.local", origin: "https://pi.local" };
const app = { id: "reader", webScheme: "http", webPort: 8080, status: "running", presence: "running" } as const;

describe("web destinations", () => {
  it("accepts only web URLs without credentials", () => {
    for (const url of ["javascript:alert(1)", "data:text/html,unsafe", "//site.test/", "not a URL", "https://me:password@site.test/"]) {
      expect(webAddress(url)).toBeNull();
    }
    expect(webAddress("https://reader.test/path?q=1#top")?.origin).toBe("https://reader.test");
  });

  it("only matches the exact origin of a unique running local HTTP service", () => {
    const url = new URL("http://pi.local:8080/book/42?a=b#page");
    expect(matchingApp(url, [app], page)).toBe("reader");
    expect(matchingApp(url, [app, { ...app, id: "other" }], page)).toBeNull();
    expect(matchingApp(url, [{ ...app, webScheme: "https" }], page)).toBeNull();
    expect(matchingApp(url, [{ ...app, status: "stopped" }], page)).toBeNull();
    expect(matchingApp(url, [{ ...app, presence: "preparing" }], page)).toBeNull();
    expect(matchingApp(url, [{ ...app, presence: "updating" }], page)).toBeNull();
    expect(matchingApp(url, [app], { ...page, origin: url.origin })).toBeNull();
    for (const other of ["http://remote.test:8080", "http://pi.local:8081", "https://pi.local:8080", "http://me@pi.local:8080"]) {
      expect(matchingApp(new URL(other), [app], page)).toBeNull();
    }
  });
});
