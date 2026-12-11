// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { WireguardSettingsRequest } from "@/api/generated/WireguardSettingsRequest";
import { t } from "@/i18n";
import { ServerDialog } from "./ServerDialog";

const initial: WireguardSettingsRequest = { enabled: true, endpoint: "", port: 51822, subnet: "10.14.0.0/24", routeAll: false, dns: "1.1.1.1" };

function open(onSave = vi.fn(async () => null as string | null), hasDevices = false) {
  render(<ServerDialog initial={initial} lan={["192.168.8.0/24"]} hasDevices={hasDevices} onCancel={vi.fn()} onSave={onSave} />);
  const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(t(label as never)), { target: { value } });
  const save = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: t("common.save") })));
  return { onSave, type, save };
}

describe("ServerDialog", () => {
  it("sends the whole form with the suggested port and the home network route", async () => {
    const { onSave, type, save } = open();
    expect(screen.getByText(/192\.168\.8\.0\/24/)).toBeTruthy();
    type("settings.remote.wireguard.endpoint", " home.example.com ");
    await save();
    expect(onSave).toHaveBeenCalledWith({ ...initial, endpoint: "home.example.com" });
  });

  it("asks for the address and a valid port before saving", async () => {
    const { onSave, type, save } = open();
    await save();
    expect(screen.getByText(t("settings.remote.wireguard.endpointMissing"))).toBeTruthy();
    type("settings.remote.wireguard.endpoint", "home.example.com");
    type("settings.remote.wireguard.port", "53");
    await save();
    expect(screen.getByText(t("settings.remote.wireguard.portRange"))).toBeTruthy();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("routes all traffic when chosen and shows the server's answer", async () => {
    const onSave = vi.fn(async () => "Port 51820 is already in use");
    const { type, save } = open(onSave);
    type("settings.remote.wireguard.endpoint", "203.0.113.9");
    fireEvent.click(screen.getByRole("radio", { name: t("settings.remote.wireguard.routeAll") }));
    await save();
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ routeAll: true }));
    expect(screen.getByRole("alert").textContent).toBe("Port 51820 is already in use");
  });

  it("locks the network while devices exist", () => {
    open(undefined, true);
    expect((screen.getByLabelText(t("settings.remote.wireguard.subnet")) as HTMLInputElement).disabled).toBe(true);
  });
});
