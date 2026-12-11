// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { WireguardStatusDto } from "@/api/generated/WireguardStatusDto";
import { t } from "@/i18n";
import type { Resource } from "../../useResource";
import { WireguardGroup } from "./WireguardGroup";

const api = vi.hoisted(() => ({
  status: vi.fn(), install: vi.fn(async () => undefined), configure: vi.fn(), addClient: vi.fn(),
  setClient: vi.fn(async () => undefined), removeClient: vi.fn(async () => undefined),
  config: vi.fn(async () => ({ fileName: "phone.conf", text: "[Interface]\nPrivateKey = x\n" })),
}));
vi.mock("@/api/wireguard", () => ({ wireguardApi: api }));

const base: WireguardStatusDto = {
  toolsInstalled: true, server: null, running: false, clients: [], suggestedPort: 51822, suggestedSubnet: "10.14.0.0/24",
  lan: ["192.168.8.0/24"], foreign: [{ name: "lar-wireguard", image: "wg-easy", ports: [51820], running: true }],
};
const server = { enabled: true, endpoint: "home.example.com", port: 51822, subnet: "10.14.0.0/24", address: "10.14.0.1", routeAll: false, dns: "", publicKey: "k" };
const phone = { id: 1, name: "phone", address: "10.14.0.2", enabled: true, createdAt: "2026-12-01T00:00:00Z", latestHandshake: null, endpoint: null, rxBytes: 0, txBytes: 0 };

function show(data: WireguardStatusDto) {
  const resource: Resource<WireguardStatusDto> = { data, failed: false, reload: vi.fn(async () => undefined), set: vi.fn() };
  render(<WireguardGroup status={resource} />);
  return resource;
}

describe("WireguardGroup", () => {
  beforeEach(() => vi.clearAllMocks());

  it("offers to install the tools when they are missing", async () => {
    const resource = show({ ...base, toolsInstalled: false, foreign: [] });
    expect(screen.getByText(t("settings.remote.wireguard.notInstalled"))).toBeTruthy();
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.install") })));
    expect(api.install).toHaveBeenCalled();
    expect(resource.reload).toHaveBeenCalled();
  });

  it("names the wg-easy app it leaves alone and opens the setup form", () => {
    show(base);
    expect(screen.getByText(t("settings.remote.wireguard.neighbour", { name: "lar-wireguard" }))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.setUp") }));
    expect((screen.getByLabelText(t("settings.remote.wireguard.port")) as HTMLInputElement).value).toBe("51822");
  });

  it("lists devices, switches one off and shows its QR code", async () => {
    show({ ...base, server, running: true, clients: [phone] });
    expect(screen.getByText(t("settings.remote.wireguard.router", { port: 51822 }), { exact: false })).toBeTruthy();
    await act(async () => void fireEvent.click(screen.getByRole("switch", { name: t("settings.remote.wireguard.deviceSwitch", { name: "phone" }) })));
    expect(api.setClient).toHaveBeenCalledWith(1, false);
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.show") })));
    expect(api.config).toHaveBeenCalledWith(1);
    expect(screen.getByRole("img", { name: t("settings.remote.wireguard.qr", { name: "phone" }) })).toBeTruthy();
  });

  it("removes a device only after a second tap", async () => {
    show({ ...base, server, running: true, clients: [phone] });
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.show") })));
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.remove") })));
    expect(api.removeClient).not.toHaveBeenCalled();
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.removeConfirm") })));
    expect(api.removeClient).toHaveBeenCalledWith(1);
  });

  it("adds a device and opens its QR code right away", async () => {
    api.addClient.mockResolvedValue({ ...phone, id: 2, name: "laptop" });
    show({ ...base, server, running: true });
    fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.add") }));
    fireEvent.change(screen.getByLabelText(t("settings.remote.wireguard.deviceName")), { target: { value: "laptop" } });
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.wireguard.create") })));
    expect(api.addClient).toHaveBeenCalledWith("laptop");
    expect(api.config).toHaveBeenCalledWith(2);
  });
});
