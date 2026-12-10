import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { t } from "@/i18n";
import { cloudErrorText } from "./cloudErrors";

describe("cloudErrorText", () => {
  it("explains the same code differently per step", () => {
    const conflict = new ApiError(409, "conflict", "x");
    expect(cloudErrorText("authorize", conflict)).toBe(t("files.cloud.error.expired"));
    expect(cloudErrorText("change", conflict)).toBe(t("files.cloud.error.busy"));
  });

  it("explains a wrong pasted address", () => {
    expect(cloudErrorText("authorize", new ApiError(400, "invalid", "x"))).toBe(t("files.cloud.error.badAddress"));
  });

  it("falls back to the general sentences", () => {
    expect(cloudErrorText("create", new ApiError(0, "network", "x"))).toBe(cloudErrorText("change", new ApiError(0, "network", "x")));
  });
});
