import { describe, expect, it } from "vitest";
import { consoleUrl } from "./consoleUrl";

describe("consoleUrl", () => {
  it("follows the page's scheme and host", () => {
    expect(consoleUrl({ protocol: "https:", host: "lar.local" }, "home-assistant")).toBe(
      "wss://lar.local/api/v1/vms/home-assistant/console",
    );
    expect(consoleUrl({ protocol: "http:", host: "10.0.0.2:3000" }, "a.b")).toBe("ws://10.0.0.2:3000/api/v1/vms/a.b/console");
  });
});
