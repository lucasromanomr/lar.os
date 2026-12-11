import { describe, expect, it } from "vitest";
import { passwordFormError } from "./passwordRules";

describe("passwordFormError", () => {
  it("checks each rule in order", () => {
    expect(passwordFormError({ current: "", next: "brand-new-pass", repeat: "brand-new-pass" })).toBe("settings.account.password.needCurrent");
    expect(passwordFormError({ current: "old", next: "ááááááá", repeat: "ááááááá" })).toBe("settings.account.password.tooShort");
    expect(passwordFormError({ current: "old", next: "brand-new-pass", repeat: "brand-new-pas" })).toBe("settings.account.password.mismatch");
    expect(passwordFormError({ current: "same-pass", next: "same-pass", repeat: "same-pass" })).toBe("settings.account.password.same");
    expect(passwordFormError({ current: "old", next: "brand-new-pass", repeat: "brand-new-pass" })).toBeNull();
  });
});
