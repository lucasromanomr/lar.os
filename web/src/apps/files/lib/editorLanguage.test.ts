import { describe, expect, it } from "vitest";
import { editorLanguage } from "./editorLanguage";

describe("editorLanguage", () => {
  it("knows languages by extension, whatever the case", () => {
    expect(editorLanguage("main.RS")).toBe("rust");
    expect(editorLanguage("App.tsx")).toBe("typescript");
    expect(editorLanguage("lar.service")).toBe("ini");
  });

  it("knows files named after their language", () => {
    expect(editorLanguage("Dockerfile")).toBe("dockerfile");
    expect(editorLanguage("Dockerfile.dev")).toBe("dockerfile");
    expect(editorLanguage("docker-compose.override.yml")).toBe("yaml");
    expect(editorLanguage(".bashrc")).toBe("shell");
  });

  it("leaves other files as plain text", () => {
    expect(editorLanguage("notes.txt")).toBeNull();
    expect(editorLanguage("README")).toBeNull();
  });
});
