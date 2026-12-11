import { describe, expect, it } from "vitest";
import { accelerationLabels, engineLabel } from "./acceleration";

describe("acceleration labels", () => {
  it("names hardware back ends and the processor", () => {
    expect(engineLabel("vaapi", true)).toBe("GPU (VA-API)");
    expect(engineLabel("software", false)).toBe("processor");
    expect(engineLabel("newthing", true)).toBe("GPU (NEWTHING)");
  });

  it("labels decoding and encoding apart, as on a Raspberry Pi 5", () => {
    const pi = { decoder: "drm", hardwareDecode: true, encoder: "software", hardwareEncode: false };
    expect(accelerationLabels(pi)).toEqual({ decode: "GPU (Raspberry Pi)", encode: "processor" });
  });
});
