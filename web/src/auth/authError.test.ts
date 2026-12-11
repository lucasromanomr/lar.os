import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { authErrorKey } from "./authError";

describe("authErrorKey", () => {
  it("maps API codes to messages", () => {
    expect(authErrorKey(new ApiError(401, "unauthorized", ""))).toBe("auth.error.invalidCredentials");
    expect(authErrorKey(new ApiError(429, "rate_limited", ""))).toBe("auth.error.rateLimited");
    expect(authErrorKey(new ApiError(0, "network", ""))).toBe("auth.error.network");
    expect(authErrorKey(new ApiError(400, "two_factor_wrong_code", ""))).toBe("auth.error.wrongCode");
    expect(authErrorKey(new ApiError(400, "two_factor_challenge_expired", ""))).toBe("auth.error.challengeExpired");
    expect(authErrorKey(new ApiError(400, "passkeys_unknown", ""))).toBe("auth.error.passkeyUnknown");
    expect(authErrorKey(new ApiError(400, "passkeys_need_name", ""))).toBe("errors.passkeysNeedName");
    expect(authErrorKey(new ApiError(500, "internal", ""))).toBe("auth.error.generic");
    expect(authErrorKey(new Error("x"))).toBe("auth.error.generic");
  });
});
