import { describe, expect, it } from "vitest";
import { describeAgent } from "./userAgent";

describe("describeAgent", () => {
  it("names common browsers and systems", () => {
    expect(describeAgent("Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1"))
      .toEqual({ browser: "Safari", os: "iPhone", device: "phone" });
    expect(describeAgent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0"))
      .toEqual({ browser: "Edge", os: "Windows", device: "computer" });
    expect(describeAgent("Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0 Mobile Safari/537.36"))
      .toEqual({ browser: "Chrome", os: "Android", device: "phone" });
    expect(describeAgent("Mozilla/5.0 (iPad; CPU OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/143.0 Mobile/15E148 Safari/604.1"))
      .toEqual({ browser: "Chrome", os: "iPad", device: "tablet" });
    expect(describeAgent("Mozilla/5.0 (Macintosh; Intel Mac OS X 15.1; rv:146.0) Gecko/20100101 Firefox/146.0"))
      .toEqual({ browser: "Firefox", os: "Mac", device: "computer" });
  });

  it("leaves unknown parts empty", () => {
    expect(describeAgent(null)).toEqual({ browser: null, os: null, device: "computer" });
    expect(describeAgent("curl/8.11.0")).toEqual({ browser: null, os: null, device: "computer" });
  });
});
