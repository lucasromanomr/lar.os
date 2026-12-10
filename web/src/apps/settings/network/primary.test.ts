import { describe, expect, it } from "vitest";
import type { NetworkInterfaceDto } from "@/api/generated/NetworkInterfaceDto";
import { currentChoice, primaryOptions } from "./primary";

const iface = (name: string, kind: NetworkInterfaceDto["kind"], over: Partial<NetworkInterfaceDto> = {}): NetworkInterfaceDto => ({
  name, kind, state: "connected", mac: null, ipv4: [], ipv6: [], gateway: "10.0.0.1", connection: name, isPrimary: false, ...over,
});

describe("primaryOptions", () => {
  it("offers automatic plus one eligible interface per kind", () => {
    const options = primaryOptions([iface("eth0", "ethernet"), iface("wlan0", "wifi"), iface("docker0", "other")], null);
    expect(options).toEqual([
      { value: "auto", iface: null },
      { value: "ethernet", iface: "eth0" },
      { value: "wifi", iface: "wlan0" },
    ]);
    expect(currentChoice(options, null)).toBe("auto");
    expect(currentChoice(options, "wlan0")).toBe("wifi");
  });

  it("leaves out interfaces without a gateway or link", () => {
    const options = primaryOptions([iface("eth0", "ethernet", { gateway: null }), iface("wlan0", "wifi", { state: "disconnected" })], null);
    expect(options.map((o) => o.value)).toEqual(["auto"]);
  });

  it("keeps the saved interface even when it is down", () => {
    const options = primaryOptions([iface("eth0", "ethernet", { state: "disconnected" })], "eth0");
    expect(currentChoice(options, "eth0")).toBe("ethernet");
  });

  it("reads an unknown saved name as automatic", () => {
    expect(currentChoice(primaryOptions([], "eth9"), "eth9")).toBe("auto");
  });
});
