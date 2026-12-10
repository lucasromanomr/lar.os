import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { networkErrorKey, shareAddresses } from "./networkShare";

describe("network share rules", () => {
  it("builds the addresses other computers use", () => {
    expect(shareAddresses("192.168.8.181", "My Media")).toEqual({
      smb: "smb://192.168.8.181/My%20Media",
      windows: "\\\\192.168.8.181\\My Media",
    });
  });

  it("maps server refusals to messages", () => {
    expect(networkErrorKey(new ApiError(409, "conflict", "x"))).toBe("files.network.error.nameTaken");
    expect(networkErrorKey(new ApiError(503, "unavailable", "x"))).toBe("files.network.error.samba");
    expect(networkErrorKey(new Error("boom"))).toBe("files.error.generic");
  });
});
