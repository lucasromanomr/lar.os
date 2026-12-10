import { describe, expect, it } from "vitest";
import { planFolderUpload } from "./folderUpload";

const file = (name: string) => new File(["x"], name);

describe("planFolderUpload", () => {
  it("creates parents first and groups files by folder", () => {
    const a = file("a.jpg");
    const b = file("b.jpg");
    const c = file("c.txt");
    const plan = planFolderUpload(
      { dirs: ["Trip/2024", "Trip", "Trip/empty"], files: [{ file: a, relative: "Trip/2024/a.jpg" }, { file: c, relative: "Trip/c.txt" }, { file: b, relative: "Trip/2024/b.jpg" }] },
      "Media",
    );
    expect(plan.dirs).toEqual(["Media/Trip", "Media/Trip/2024", "Media/Trip/empty"]);
    expect(plan.groups).toEqual([{ dir: "Media/Trip/2024", files: [a, b] }, { dir: "Media/Trip", files: [c] }]);
  });

  it("works at the root", () => {
    const plan = planFolderUpload({ dirs: ["X"], files: [{ file: file("y"), relative: "X/y" }] }, "");
    expect(plan.dirs).toEqual(["X"]);
    expect(plan.groups[0]?.dir).toBe("X");
  });
});
