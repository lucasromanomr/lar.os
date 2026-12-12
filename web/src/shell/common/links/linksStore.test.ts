import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { mockLinks } from "@/api/mockLinks";
import { linkOpening } from "./linkOpening";
import { addLink, getLinks, loadLinks, removeLink, resetLinks, updateLink } from "./linksStore";

const transport = vi.fn(async (input: string, init?: RequestInit) => {
  const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
  return mockLinks(init?.method ?? "GET", new URL(input, "http://x").pathname, body);
});
const titles = () => getLinks().links.map((l) => l.title);

describe("linksStore", () => {
  afterEach(() => resetLinks());

  it("loads once and keeps the list in step with every change", async () => {
    setTransport(transport);
    expect(getLinks().loaded).toBe(false);
    await Promise.all([loadLinks(), loadLinks()]);
    expect(transport).toHaveBeenCalledOnce();
    expect(titles()).toEqual(["Router", "Home Assistant"]);

    const added = await addLink({ title: "NAS", url: "https://nas.local" }, "window");
    expect(linkOpening(added)).toBe("window");
    const edited = await updateLink(added.id, { title: "Storage", url: "https://nas.local" });
    expect(linkOpening(edited)).toBe("window");
    const router = await updateLink(1, { title: "Router", url: "https://router.local" }, "browser");
    expect(linkOpening(router)).toBe("browser");
    await removeLink(1);
    expect(linkOpening(router)).toBe("tab");
    expect(titles()).toEqual(["Home Assistant", "Storage"]);

    resetLinks();
    expect(getLinks()).toEqual({ links: [], loaded: false });
  });

  it("tries again after a failed load", async () => {
    let fail = true;
    setTransport(async (input, init) => {
      if (fail) throw new Error("offline");
      return transport(input, init);
    });
    await expect(loadLinks()).rejects.toThrow("offline");
    fail = false;
    await loadLinks();
    expect(getLinks().loaded).toBe(true);
  });

  it("ignores a load that finishes after a sign-out", async () => {
    let release = () => undefined as void;
    setTransport(async (input, init) => {
      await new Promise<void>((resolve) => (release = resolve));
      return transport(input, init);
    });
    const pending = loadLinks();
    resetLinks();
    release();
    await pending;
    expect(getLinks()).toEqual({ links: [], loaded: false });
  });

  it("keeps a link added while the first load is still running", async () => {
    let release = () => undefined as void;
    let first = true;
    setTransport(async (input, init) => {
      if (first) {
        first = false;
        await new Promise<void>((resolve) => (release = resolve));
      }
      return transport(input, init);
    });
    const pending = loadLinks();
    const adding = addLink({ title: "Printer", url: "https://printer.local" });
    release();
    await Promise.all([pending, adding]);
    expect(titles()).toContain("Printer");
  });

  it("never sends a change queued before a sign-out", async () => {
    let release = () => undefined as void;
    const methods: string[] = [];
    setTransport(async (input, init) => {
      methods.push(init?.method ?? "GET");
      if (methods.length === 1) await new Promise<void>((resolve) => (release = resolve));
      return transport(input, init);
    });
    const pending = loadLinks();
    const adding = addLink({ title: "Late", url: "https://late.local" });
    resetLinks();
    release();
    await pending;
    await expect(adding).rejects.toThrow("session changed");
    expect(methods).toEqual(["GET"]);
  });
});
