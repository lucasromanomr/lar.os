import { describe, expect, it } from "vitest";
import { joinSpace, sameSpace, spaceQuery, splitSpace, withSpace } from "./spaces";

describe("spaces", () => {
  it("splits and joins shared folder paths", () => {
    expect(splitSpace("::3/Photos/a.jpg")).toEqual({ space: 3, path: "Photos/a.jpg" });
    expect(splitSpace("::3")).toEqual({ space: 3, path: "" });
    expect(splitSpace("Documents")).toEqual({ space: null, path: "Documents" });
    expect(splitSpace("::x/a")).toEqual({ space: null, path: "::x/a" });
    expect(joinSpace(3, "")).toBe("::3");
    expect(joinSpace(3, "a")).toBe("::3/a");
    expect(joinSpace(null, "a")).toBe("a");
    expect(spaceQuery(3)).toBe("&space=3");
  });

  it("refuses actions across spaces and maps answers back", () => {
    expect(sameSpace(["::3/a", "::3/b"])).toEqual({ space: 3, paths: ["a", "b"] });
    expect(sameSpace(["::3/a", "b"])).toBeNull();
    expect(withSpace(3, { path: "", entries: [{ path: "a", name: "a" }] })).toEqual({ path: "::3", entries: [{ path: "::3/a", name: "a" }] });
  });
});
