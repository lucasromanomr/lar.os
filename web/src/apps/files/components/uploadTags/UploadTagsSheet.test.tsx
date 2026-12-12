// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { failure, json, noContent } from "@/api/mocks/respond";
import { t } from "@/i18n";
import { UploadTagsSheet } from "./UploadTagsSheet";
import { canConfigureRules, DEFAULT_TAG, rulesForSave } from "./rules";

afterEach(() => {
  setTransport(() => Promise.reject(new Error("unexpected request")));
});

const folder = "/api/v1/files/upload-tags?path=My%20Docs";
const rules = [{ extension: "pdf", color: DEFAULT_TAG }];
const save = () => screen.getByRole<HTMLButtonElement>("button", { name: t("common.save") });

describe("automatic upload tags", () => {
  it("restricts the menu, normalizes extensions and refuses ambiguous rules", () => {
    expect(canConfigureRules("")).toBe(true);
    expect(canConfigureRules("Users/mia")).toBe(false);
    expect(canConfigureRules("::3/docs")).toBe(false);
    const first = { id: 7, extension: " .PDF ", color: DEFAULT_TAG };
    expect(rulesForSave([first])).toEqual(rules);
    expect(rulesForSave([first, { ...first, id: 8, extension: "pdf" }])).toBeNull();
    for (const extension of ["", "../pdf", "*", ".pdf.zip", "a".repeat(17)]) {
      expect(rulesForSave([{ ...first, extension }])).toBeNull();
    }
  });

  it("tests a draft and saves the same mapping only on explicit confirmation", async () => {
    const written: unknown[] = [];
    const saved = vi.fn();
    setTransport(async (url, init) => {
      if (url === folder && init?.method === "GET") return json(200, []);
      written.push([init?.method, url, init?.body]);
      return init?.method === "POST" ? json(200, DEFAULT_TAG) : noContent();
    });
    render(<UploadTagsSheet path="My Docs" onClose={vi.fn()} onSaved={saved} />);
    fireEvent.click(await screen.findByRole("button", { name: t("files.autoTags.add") }));
    fireEvent.change(screen.getByLabelText(t("files.autoTags.sample")), { target: { value: "docs + bills.PDF" } });
    fireEvent.click(screen.getByText(t("files.autoTags.preview")));
    expect(await screen.findByText(t("files.autoTags.match", { tag: t("files.tags.blue") }))).toBeTruthy();
    expect(written).toEqual([["POST", "/api/v1/files/upload-tags/preview?name=docs%20%2B%20bills.PDF", JSON.stringify(rules)]]);
    expect(saved).not.toHaveBeenCalled();
    fireEvent.click(save());
    await vi.waitFor(() => expect(saved).toHaveBeenCalledOnce());
    expect(written.at(-1)).toEqual(["PUT", folder, JSON.stringify(rules)]);
  });

  it("removes rules without dropping the draft when saving fails", async () => {
    const saved = vi.fn();
    let body: unknown;
    setTransport(async (_, init) => {
      if (init?.method === "GET") return json(200, rules);
      body = init?.body;
      return failure(409, "tags_unsupported", "internal text");
    });
    render(<UploadTagsSheet path="My Docs" onClose={vi.fn()} onSaved={saved} />);
    const remove = await screen.findByRole("button", { name: t("files.autoTags.remove", { n: 1 }) });
    expect(save().disabled).toBe(true);
    fireEvent.click(remove);
    fireEvent.click(save());
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(body).toBe("[]");
    expect(screen.queryByText("internal text")).toBeNull();
    expect(saved).not.toHaveBeenCalled();
    expect(save().disabled).toBe(false);
  });
});
