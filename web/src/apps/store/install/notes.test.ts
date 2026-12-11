import { describe, expect, it } from "vitest";
import { noteParts, pickText, plainNotes } from "./notes";

describe("install notes", () => {
  it("picks the user's language and falls back to English", () => {
    const text = { en: "Password", ptBr: "Senha" };
    expect(pickText(text, "pt-BR")).toBe("Senha");
    expect(pickText(text, "en")).toBe("Password");
    expect(pickText({ en: "Password", ptBr: null }, "pt-BR")).toBe("Password");
    expect(pickText(null, "en")).toBe("");
  });

  it("splits code spans out of the text", () => {
    expect(noteParts("User: `admin`\nPassword: `casaos`")).toEqual([
      { code: false, text: "User: ", at: 0 },
      { code: true, text: "admin", at: 7 },
      { code: false, text: "\nPassword: ", at: 13 },
      { code: true, text: "casaos", at: 25 },
    ]);
    expect(noteParts("a `b` c `d")).toEqual([
      { code: false, text: "a ", at: 0 },
      { code: true, text: "b", at: 3 },
      { code: false, text: " c ", at: 5 },
      { code: false, text: "`d", at: 8 },
    ]);
    expect(noteParts("<b>x</b>")).toEqual([{ code: false, text: "<b>x</b>", at: 0 }]);
  });

  it("copies the text without the backticks", () => {
    expect(plainNotes("User: `admin`")).toBe("User: admin");
  });
});
