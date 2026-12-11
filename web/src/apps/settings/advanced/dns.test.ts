import { describe, expect, it } from "vitest";
import { formatServerList, parseServerList } from "./dns";

describe("dns", () => {
  it("reads addresses separated by commas, spaces or lines", () => {
    expect(parseServerList(" 192.168.8.2,9.9.9.9\n 2606:4700:4700::1111 ")).toEqual(["192.168.8.2", "9.9.9.9", "2606:4700:4700::1111"]);
    expect(parseServerList(" , ")).toEqual([]);
  });

  it("shows the list joined by commas", () => {
    expect(formatServerList(["1.1.1.1", "1.0.0.1"])).toBe("1.1.1.1, 1.0.0.1");
  });
});
