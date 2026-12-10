import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { countText, errorText, sizeText } from "./messages";

describe("messages", () => {
  it("maps API error codes to sentences and hides unknown details", () => {
    expect(errorText(new ApiError(409, "conflict", "exists"))).toBe("An item with this name already exists.");
    expect(errorText(new ApiError(500, "internal", "disk on fire"))).toBe("Something went wrong. Try again.");
    expect(errorText(new Error("boom"))).toBe("Something went wrong. Try again.");
  });

  it("counts and sizes", () => {
    expect(countText(1)).toBe("1 item");
    expect(countText(3)).toBe("3 items");
    expect(sizeText({ kind: "dir", sizeBytes: 10 })).toBe("—");
    expect(sizeText({ kind: "file", sizeBytes: 1536 })).toBe("1.5 KB");
  });
});
