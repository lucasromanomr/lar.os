import { describe, expect, it } from "vitest";
import { onDesk, parseDesk, withIcon } from "./deskStore";

const empty = { hidden: [], added: [] };

describe("desk icons", () => {
  it("shows installed apps and hides system apps by default", () => {
    expect(onDesk(empty, "installed:jellyfin")).toBe(true);
    expect(onDesk(empty, "files")).toBe(false);
  });

  it("takes an installed app off and puts it back", () => {
    const off = withIcon(empty, "installed:jellyfin", false);
    expect(off).toEqual({ hidden: ["installed:jellyfin"], added: [] });
    expect(onDesk(off, "installed:jellyfin")).toBe(false);
    expect(withIcon(off, "installed:jellyfin", true)).toEqual(empty);
  });

  it("puts a system app on the desk once and takes it off", () => {
    const on = withIcon(withIcon(empty, "files", true), "files", true);
    expect(on.added).toEqual(["files"]);
    expect(onDesk(on, "files")).toBe(true);
    expect(withIcon(on, "files", false)).toEqual(empty);
  });

  it("reads only well-formed saved lists", () => {
    expect(parseDesk(null)).toEqual(empty);
    expect(parseDesk("not json")).toEqual(empty);
    expect(parseDesk('{"hidden":["installed:a","installed:a",3],"added":"files"}')).toEqual({ hidden: ["installed:a"], added: [] });
  });
});
