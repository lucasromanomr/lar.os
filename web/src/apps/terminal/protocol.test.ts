import { describe, expect, it } from "vitest";
import { parseExit, resizeMessage, terminalUrl } from "./protocol";

describe("terminal protocol", () => {
  it("builds ws and wss URLs with clamped sizes", () => {
    expect(terminalUrl({ protocol: "http:", host: "lar.local:3000" }, 120, 40)).toBe("ws://lar.local:3000/api/v1/terminal/ws?cols=120&rows=40");
    expect(terminalUrl({ protocol: "https:", host: "lar.example" }, 2, 999)).toBe("wss://lar.example/api/v1/terminal/ws?cols=10&rows=200");
  });

  it("encodes resize messages", () => {
    expect(JSON.parse(resizeMessage(80.4, 24))).toEqual({ type: "resize", cols: 80, rows: 24 });
  });

  it("reads exit frames and ignores anything else", () => {
    expect(parseExit('{"type":"exit","code":0}')).toBe(0);
    expect(parseExit('{"type":"exit","code":null}')).toBeNull();
    expect(parseExit('{"type":"other"}')).toBeUndefined();
    expect(parseExit("not json")).toBeUndefined();
  });
});
