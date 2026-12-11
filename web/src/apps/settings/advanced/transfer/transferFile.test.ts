// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { base64ToBytes, fileToBase64, settingsFileName } from "./transferFile";

describe("transferFile", () => {
  it("names the file after the local date", () => {
    expect(settingsFileName(new Date(2026, 0, 5, 23, 59))).toBe("laros-settings-2026-01-05.larsettings");
  });

  it("turns base64 into bytes and a file into base64", async () => {
    expect(Array.from(base64ToBytes(btoa("\u0000ÿA")))).toEqual([0, 255, 65]);
    expect(await fileToBase64(new Blob([new Uint8Array([1, 2, 3])]))).toBe("AQID");
  });
});
