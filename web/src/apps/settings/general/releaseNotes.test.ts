import { describe, expect, it } from "vitest";
import { parseNotes, plainInline } from "./releaseNotes";

describe("plainInline", () => {
  it("drops inline marks and keeps link text", () => {
    expect(plainInline("**Bold** and _soft_ `code` [docs](https://x.test)")).toBe("Bold and soft code docs");
    expect(plainInline("snake_case_name stays")).toBe("snake_case_name stays");
    expect(plainInline("<script>alert(1)</script>")).toBe("<script>alert(1)</script>");
  });
});

describe("parseNotes", () => {
  it("splits headings, items and paragraphs", () => {
    const notes = "## What's new\r\n\n- One\n* Two\n1. Three\n\nA long\nparagraph.\n\n---\n```\n";
    expect(parseNotes(notes).map(({ kind, text }) => ({ kind, text }))).toEqual([
      { kind: "heading", text: "What's new" },
      { kind: "item", text: "One" },
      { kind: "item", text: "Two" },
      { kind: "item", text: "Three" },
      { kind: "paragraph", text: "A long paragraph." },
    ]);
  });

  it("is empty for empty notes", () => {
    expect(parseNotes("")).toEqual([]);
    expect(parseNotes("\n\n")).toEqual([]);
  });
});
