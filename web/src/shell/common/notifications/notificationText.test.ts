import { describe, expect, it } from "vitest";
import { camelCode, notificationText } from "./notificationText";

describe("notificationText", () => {
  it("words known codes with their params", () => {
    const text = notificationText({ code: "sign_in_blocked", params: { address: "10.0.0.9", username: "x" }, message: "m" });
    expect(text.title).toContain("10.0.0.9");
    expect(text.body).toContain("x");
  });

  it("falls back to the server's message for unknown codes", () => {
    expect(notificationText({ code: "brand_new_event", params: {}, message: "Something happened" })).toEqual({ title: "Something happened", body: "" });
  });

  it("turns codes into catalog keys", () => {
    expect(camelCode("disk_health_failing")).toBe("diskHealthFailing");
  });
});
