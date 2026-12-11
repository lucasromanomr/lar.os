import { describe, expect, it } from "vitest";
import { addFolder, browsable, canShare, parentOf, removeFolder, setWritable } from "./sharedFolderList";

describe("sharedFolderList", () => {
  it("hides the home folders, refuses the root and folders already chosen", () => {
    expect(browsable(["Media", "Users", "Documents/Users"])).toEqual(["Media", "Documents/Users"]);
    expect(canShare("", [])).toBe(false);
    expect(canShare("Media/Photos", [{ path: "Media", writable: false }])).toBe(true);
    expect(canShare("Media", [{ path: "Media", writable: false }])).toBe(false);
    expect(parentOf("Media/Photos")).toBe("Media");
    expect(parentOf("Media")).toBe("");
  });

  it("adds read only once, switches access and removes", () => {
    let list = addFolder([], "Media");
    list = addFolder(list, "Media");
    expect(list).toEqual([{ path: "Media", writable: false }]);
    list = setWritable(list, "Media", true);
    expect(list).toEqual([{ path: "Media", writable: true }]);
    expect(removeFolder(list, "Media")).toEqual([]);
  });
});
