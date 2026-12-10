// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { RouteDto } from "@/api/generated/RouteDto";
import { type MessageKey, t } from "@/i18n";
import { ExposeDialog } from "./ExposeDialog";

const route = (id: number, appId: string): RouteDto => ({ id, hostname: `${appId}.lan`, target: "", gate: true, appId, enabled: true });

function open(routes = [route(1, "immich"), route(2, "jellyfin")]) {
  const onSave = vi.fn(async () => null as MessageKey | null);
  render(<ExposeDialog routes={routes} onCancel={vi.fn()} onSave={onSave} />);
  const port = (value: string) => fireEvent.change(screen.getByLabelText(t("settings.remote.expose.port")), { target: { value } });
  const publish = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.publish") })));
  const funnel = () => fireEvent.click(screen.getByRole("radio", { name: t("settings.remote.expose.funnel") }));
  return { onSave, port, publish, funnel };
}

describe("ExposeDialog", () => {
  it("serves the chosen app to the tailnet on a free high port", async () => {
    const { onSave, port, publish } = open();
    fireEvent.change(screen.getByLabelText(t("settings.remote.app")), { target: { value: "2" } });
    port("9000");
    await publish();
    expect(onSave).toHaveBeenCalledWith({ routeId: 2, mode: "tailnet", port: 9000, confirmFunnel: false });
  });

  it("keeps port 443 for LarOS and refuses ports outside the range", async () => {
    const { onSave, port, publish } = open();
    port("443");
    await publish();
    expect(screen.getByText(t("settings.remote.expose.port443"))).toBeTruthy();
    port("80");
    await publish();
    expect(screen.getByText(t("settings.remote.expose.portRange"))).toBeTruthy();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("opens an app to the whole internet only after an explicit confirmation", async () => {
    const { onSave, port, publish, funnel } = open();
    funnel();
    port("9000");
    await publish();
    expect(screen.getByText(t("settings.remote.expose.funnelPorts"))).toBeTruthy();
    port("8443");
    await publish();
    expect(screen.getByRole("alert").textContent).toBe(t("settings.remote.expose.confirmNeeded"));
    expect(onSave).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("switch", { name: t("settings.remote.expose.confirm") }));
    await publish();
    expect(onSave).toHaveBeenCalledWith({ routeId: 1, mode: "funnel", port: 8443, confirmFunnel: true });
  });

  it("cannot publish without any app to serve", () => {
    open([]);
    expect(screen.getByRole("button", { name: t("settings.remote.publish") })).toHaveProperty("disabled", true);
  });
});
