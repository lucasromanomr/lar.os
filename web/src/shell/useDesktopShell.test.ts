// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { isTyping } from "./useDesktopShell";

describe("isTyping", () => {
  it("is true for fields that raise a keyboard", () => {
    const text = document.createElement("input");
    const area = document.createElement("textarea");
    const search = Object.assign(document.createElement("input"), { type: "search" });
    expect([text, area, search].map((el) => isTyping(el))).toEqual([true, true, true]);
  });

  it("is false for buttons, toggles and nothing", () => {
    const box = Object.assign(document.createElement("input"), { type: "checkbox" });
    expect([document.createElement("button"), box, null, document.body].map((el) => isTyping(el))).toEqual([
      false,
      false,
      false,
      false,
    ]);
  });
});
