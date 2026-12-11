import { describe, expect, it } from "vitest";
import { fromBase64Url, isCancelled, toBase64Url } from "./passkeyCeremony";

describe("passkeyCeremony", () => {
  it("round-trips base64url without padding", () => {
    const bytes = Uint8Array.from([0, 1, 250, 251, 252, 253, 254, 255]);
    const text = toBase64Url(bytes);
    expect(text).toBe("AAH6-_z9_v8");
    expect([...fromBase64Url(text)]).toEqual([...bytes]);
    expect(toBase64Url(new Uint8Array([0, 0, 0, 0, 0, 0, 0, 1]))).toBe("AAAAAAAAAAE");
  });

  it("treats a closed passkey sheet as a cancel", () => {
    expect(isCancelled(new DOMException("x", "NotAllowedError"))).toBe(true);
    expect(isCancelled(new DOMException("x", "InvalidStateError"))).toBe(false);
    expect(isCancelled(new Error("x"))).toBe(false);
  });
});
