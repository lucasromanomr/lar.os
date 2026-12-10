import { describe, expect, it } from "vitest";
import { kindKey, mismatchedExtension, opensAsText, viewersFor } from "./openWith";

const file = (name: string) => ({ name, kind: "file" as const });

describe("openWith", () => {
  it("offers viewers that match the content", () => {
    expect(viewersFor({ kind: "image", mime: "image/png" })).toEqual(["image"]);
    expect(viewersFor({ kind: "image", mime: "image/heif" })).toEqual([]);
    expect(viewersFor({ kind: "document", mime: "application/pdf" })).toEqual(["pdf"]);
    expect(viewersFor({ kind: "document", mime: "application/epub+zip" })).toEqual([]);
    expect(viewersFor({ kind: "text", mime: "text/plain" })).toEqual(["text"]);
    expect(viewersFor({ kind: "application", mime: "application/x-executable" })).toEqual([]);
  });

  it("describes kinds, unknown included", () => {
    expect(kindKey("archive")).toBe("files.openWith.kind.archive");
    expect(kindKey("weird")).toBe("files.openWith.kind.unknown");
  });

  it("notices names that hide the real type", () => {
    expect(mismatchedExtension(file("scan"), { extension: "png", kind: "image" })).toBe("png");
    expect(mismatchedExtension(file("a.png"), { extension: "png", kind: "image" })).toBeNull();
    expect(mismatchedExtension(file("notes"), { extension: "txt", kind: "text" })).toBeNull();
  });

  it("opens notes and code as text", () => {
    expect(opensAsText(file("README.md"))).toBe(true);
    expect(opensAsText(file("config.yaml"))).toBe(true);
    expect(opensAsText(file("photo.jpg"))).toBe(false);
  });
});
