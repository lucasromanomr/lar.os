import { describe, expect, it } from "vitest";
import { addFolder, candidates, removeFolder, setWritable } from "./sharedFolderList";

describe("sharedFolderList", () => {
  it("offers root folders not chosen yet, never the home folders", () => {
    expect(candidates(["Media", "Users", "Documents"], [{ path: "Media", writable: false }])).toEqual(["Documents"]);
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
