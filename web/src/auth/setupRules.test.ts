import { describe, expect, it } from "vitest";
import { setupProblem } from "./setupRules";

describe("setupProblem", () => {
  it("accepts a valid account, lowercasing and trimming the name", () => {
    expect(setupProblem("  Lucas.R_1-x ", "12345678", "12345678")).toBeNull();
  });

  it("checks the username length after trimming", () => {
    expect(setupProblem(" ab ", "12345678", "12345678")).toEqual({ field: "username", key: "auth.error.usernameLength" });
    expect(setupProblem("a".repeat(33), "12345678", "12345678")?.key).toBe("auth.error.usernameLength");
    expect(setupProblem("a".repeat(32), "12345678", "12345678")).toBeNull();
  });

  it("rejects characters the server does not allow", () => {
    expect(setupProblem("lu cas", "12345678", "12345678")?.key).toBe("auth.error.usernameChars");
    expect(setupProblem("lucás", "12345678", "12345678")?.key).toBe("auth.error.usernameChars");
  });

  it("needs a password of at least 8 characters", () => {
    expect(setupProblem("lucas", "1234567", "1234567")).toEqual({ field: "password", key: "auth.error.passwordShort" });
  });

  it("needs both passwords to match", () => {
    expect(setupProblem("lucas", "12345678", "12345679")).toEqual({ field: "confirm", key: "auth.error.mismatch" });
  });
});
