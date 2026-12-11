import { describe, expect, it } from "vitest";
import { SUGGESTED, notAdded, sourcesById } from "./suggestions";

describe("notAdded", () => {
  it("leaves out stores already added by address", () => {
    expect(notAdded(SUGGESTED, [SUGGESTED[0]?.url ?? ""]).map((s) => s.name)).toEqual(["LinuxServer", "Runtipi"]);
    expect(notAdded(SUGGESTED, [])).toHaveLength(3);
  });
});

describe("sourcesById", () => {
  it("maps ids to sources", () => {
    expect(sourcesById([{ id: "bigbear", name: "Big Bear" }]).get("bigbear")?.name).toBe("Big Bear");
  });
});
