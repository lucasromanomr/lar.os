import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { isMissing, needsReopen, publicErrorKey } from "./publicError";

describe("publicErrorKey", () => {
  it("maps known codes", () => {
    expect(publicErrorKey(new ApiError(401, "unauthorized", "x"))).toBe("share.public.wrongPassword");
    expect(publicErrorKey(new ApiError(429, "rate_limited", "x"))).toBe("share.public.tooMany");
    expect(publicErrorKey(new ApiError(0, "network", "x"))).toBe("share.public.network");
  });

  it("treats any 404 as a missing link", () => {
    expect(publicErrorKey(new ApiError(404, "whatever", "x"))).toBe("share.public.missing");
    expect(isMissing(new ApiError(404, "not_found", "x"))).toBe(true);
    expect(isMissing(new ApiError(500, "internal", "x"))).toBe(false);
  });

  it("falls back to a generic message", () => {
    expect(publicErrorKey(new ApiError(500, "internal", "x"))).toBe("share.public.generic");
    expect(publicErrorKey(new Error("boom"))).toBe("share.public.generic");
  });
});

describe("needsReopen", () => {
  it("reopens the link for an expired grant or a gone link only", () => {
    expect(needsReopen("unauthorized")).toBe(true);
    expect(needsReopen("not_found")).toBe(true);
    expect(needsReopen("network")).toBe(false);
    expect(needsReopen("internal")).toBe(false);
  });
});
