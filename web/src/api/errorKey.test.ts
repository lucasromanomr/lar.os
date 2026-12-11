import { describe, expect, it } from "vitest";
import { ApiError } from "./client";
import { apiErrorKey, apiErrorText, ruleError } from "./errorKey";

describe("apiErrorKey", () => {
  const own = { invalid: "welcome.server.invalid" } as const;

  it("prefers the screen's own wording, then the shared one, then the fallback", () => {
    expect(apiErrorKey(new ApiError(400, "invalid", "x"), own, "welcome.error")).toBe("welcome.server.invalid");
    expect(apiErrorKey(new ApiError(403, "trial_mode", "x"), own, "welcome.error")).toBe("errors.trialMode");
    expect(apiErrorKey(new ApiError(500, "internal", "x"), own, "welcome.error")).toBe("welcome.error");
    expect(apiErrorKey(new TypeError("offline"), own, "welcome.error")).toBe("welcome.error");
  });

  it("maps a rule's code to its own errors key before the screen's wording", () => {
    const conflict = { app_port_in_use: "welcome.error" } as const;
    expect(apiErrorKey(new ApiError(409, "app_port_in_use", "x"), conflict, "welcome.error")).toBe("errors.appPortInUse");
    expect(apiErrorKey(new ApiError(400, "custom_bad_port", "x"), {}, "welcome.error")).toBe("errors.customBadPort");
  });

  it("falls back when the catalog has no key for the code", () => {
    expect(apiErrorKey(new ApiError(400, "some_future_rule", "x"), own, "welcome.error")).toBe("welcome.error");
  });
});

describe("apiErrorText", () => {
  it("fills the rule's params into the translated text", () => {
    const error = new ApiError(409, "app_port_in_use", "port 8080 is already in use, try 8083", { port: "8080", suggestion: "8083" });
    const text = apiErrorText(error, {}, "welcome.error");
    expect(text).toContain("8080");
    expect(text).toContain("8083");
    expect(text).not.toContain("{");
  });

  it("works for rules that did not come from a failed call", () => {
    expect(apiErrorText(ruleError("app_service_unknown", { service: "db" }), {}, "welcome.error")).toContain("db");
  });

  it("includes the image and required platform in a Store compatibility error", () => {
    const error = ruleError("app_image_platform_unsupported", { image: "worker:1", platform: "linux/arm64" });
    expect(apiErrorKey(error, {}, "welcome.error")).toBe("errors.appImagePlatformUnsupported");
    expect(apiErrorText(error, {}, "welcome.error")).toContain("worker:1");
    expect(apiErrorText(error, {}, "welcome.error")).toContain("linux/arm64");
  });
});
