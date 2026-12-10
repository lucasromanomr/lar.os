import { describe, expect, it } from "vitest";
import { nameProblem, normalizePath, parseUsers, pathProblem, requestFromForm, smbPasswordProblem, usersProblem, validateShare } from "./shareForm";

describe("share form rules", () => {
  it("parses user lists", () => {
    expect(parseUsers(" lucas, ana  lucas,,")).toEqual(["lucas", "ana"]);
    expect(parseUsers("")).toEqual([]);
  });

  it("normalizes paths against the files root", () => {
    expect(normalizePath(" /Media/Movies/ ")).toBe("Media/Movies");
    expect(normalizePath("/")).toBe("");
  });

  it("checks names", () => {
    expect(nameProblem("Media", [])).toBe(null);
    expect(nameProblem("  ", [])).toBe("settings.sharing.error.nameLength");
    expect(nameProblem("a".repeat(33), [])).toBe("settings.sharing.error.nameLength");
    expect(nameProblem("Fotos!", [])).toBe("settings.sharing.error.nameChars");
    expect(nameProblem("Músicas", [])).toBe("settings.sharing.error.nameChars");
    expect(nameProblem("HOMES", [])).toBe("settings.sharing.error.nameReserved");
    expect(nameProblem("media", ["Media"])).toBe("settings.sharing.error.nameTaken");
  });

  it("checks folders", () => {
    expect(pathProblem("")).toBe(null);
    expect(pathProblem("", false)).toBe("settings.sharing.error.pathRoot");
    expect(pathProblem("Media/Movies")).toBe(null);
    expect(pathProblem("Media/../etc")).toBe("settings.sharing.error.pathSegments");
    expect(pathProblem("a//b")).toBe("settings.sharing.error.pathSegments");
    expect(pathProblem("a/ b")).toBe("settings.sharing.error.pathSegments");
    expect(pathProblem("100%")).toBe("settings.sharing.error.pathChars");
    expect(pathProblem("a\\b")).toBe("settings.sharing.error.pathChars");
    expect(pathProblem("a\nb")).toBe("settings.sharing.error.pathChars");
  });

  it("checks users", () => {
    expect(usersProblem([], false)).toBe("settings.sharing.error.usersRequired");
    expect(usersProblem([], true)).toBe(null);
    expect(usersProblem(["root"], true)).toBe("settings.sharing.error.userInvalid");
    expect(usersProblem(["_svc"], true)).toBe("settings.sharing.error.userInvalid");
  });

  it("collects all errors and builds the request", () => {
    const form = { name: " Media ", path: "/Media/", readOnly: true, guestAccess: false, users: "lucas" };
    expect(validateShare(form, [])).toEqual({});
    expect(validateShare({ ...form, users: "" }, ["media"])).toEqual({
      name: "settings.sharing.error.nameTaken",
      users: "settings.sharing.error.usersRequired",
    });
    expect(requestFromForm(form)).toEqual({ name: "Media", path: "Media", readOnly: true, guestAccess: false, users: ["lucas"] });
  });

  it("checks share passwords", () => {
    expect(smbPasswordProblem("short", "short")).toBe("settings.sharing.error.passwordLength");
    expect(smbPasswordProblem("long enough", "long enougH")).toBe("settings.sharing.error.passwordMismatch");
    expect(smbPasswordProblem("tab\there!", "tab\there!")).toBe("settings.sharing.error.passwordChars");
    expect(smbPasswordProblem("long enough", "long enough")).toBe(null);
  });
});
