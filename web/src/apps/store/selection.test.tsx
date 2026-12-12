// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from "@testing-library/react";
import { existsSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import en from "@/i18n/en.json";
import pt from "@/i18n/pt-BR.json";
import listings from "@/i18n/store-selection.json";
import { AppDirectory } from "./AppDirectory";
import directory from "./directory.json";
import { Screenshots } from "./Screenshots";
import { SELECTION, selectionGuide } from "./selection";
import { SourceRow } from "./sources/SourceRow";
import { StoreGuide } from "./StoreGuide";

describe("LarOS editorial content", () => {
  it("ships an article and local pictures for every bundled recipe", () => {
    for (const key of Object.keys(listings)) {
      const guide = selectionGuide({ id: "laros--" + key, storeId: SELECTION });
      expect(guide?.steps.split("\n")).toHaveLength(3);
      expect(guide?.project).toMatch(/^https:\/\/github\.com\//);
      for (const suffix of [".png", ".webp", "-2.webp"]) {
        expect(existsSync("public/images/store/" + key + suffix)).toBe(true);
      }
    }
    const guide = selectionGuide({ id: "laros--memos", storeId: SELECTION });
    if (!guide) throw new Error("Memos guide missing");
    render(<StoreGuide guide={guide} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    expect(screen.getByRole("link").getAttribute("href")).toBe("https://github.com/usememos/memos");
    expect(screen.getByText(guide.storage)).toBeTruthy();
  });

  it("never attaches a first-party guide to another source or an unknown id", () => {
    expect(selectionGuide({ storeId: "laros", id: "laros--memos" })).toBeNull();
    expect(selectionGuide({ storeId: SELECTION, id: "constructor" })).toBeNull();
  });

  it("shows the included source without network actions", () => {
    const source = { id: SELECTION, name: "LarOS", builtin: true, enabled: true, kind: "bundled", url: "", appCount: 5 };
    render(<SourceRow source={source} onChanged={vi.fn()} onError={vi.fn()} />);
    expect(screen.getByText("LarOS picks")).toBeTruthy();
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("drops duplicates and failed pictures without taking down the page", () => {
    render(<Screenshots images={["/one", "/one", "/two"]} name="Example" />);
    expect(screen.getAllByRole("img")).toHaveLength(2);
    fireEvent.error(screen.getByAltText("Example screenshot 1"));
    expect(screen.getAllByRole("img")).toHaveLength(1);
    fireEvent.error(screen.getByRole("img"));
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("keeps a unique, dated, bilingual directory with secure upstream links", () => {
    expect(directory.apps.length).toBeGreaterThanOrEqual(50);
    expect(new Set(directory.apps.map((entry) => entry.repo.toLowerCase())).size).toBe(directory.apps.length);
    for (const app of directory.apps) {
      expect(new URL(app.guide).protocol).toBe("https:");
      expect(app.repo).toMatch(/^[\w.-]+\/[\w.-]+$/);
      expect(app.tag).not.toMatch(/alpha|beta|nightly|preview|[-.]rc\d/i);
      expect(Date.parse(app.released)).toBeLessThanOrEqual(Date.parse(directory.checked));
      for (const lang of [en, pt]) {
        expect(Object.hasOwn(lang, "apps.store.directory.app." + app.repo)).toBe(true);
        expect(Object.hasOwn(lang, "apps.store.cat." + app.category)).toBe(true);
      }
    }
  });

  it("filters the directory without granting install privileges", () => {
    render(<AppDirectory onClose={vi.fn()} />);
    const panel = within(screen.getByRole("dialog"));
    const input = panel.getByPlaceholderText("Search by name or purpose");
    fireEvent.change(input, { target: { value: "NaViDrOmE" } });
    expect(panel.getAllByRole("article")).toHaveLength(1);
    expect(panel.queryByRole("button", { name: "Get" })).toBeNull();
    fireEvent.change(input, { target: { value: "nonexistent" } });
    expect(panel.getByRole("status")).toBeTruthy();
  });
});
