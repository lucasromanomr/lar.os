// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { ForgetDialog } from "./ForgetDialog";

const network = (inUse: boolean): WifiNetworkDto => ({
  ssid: "Casa", signalPercent: 70, security: "wpaPersonal", frequencyMhz: 5180, band: "5GHz", known: true, inUse,
});

describe("ForgetDialog", () => {
  it("warns that a saved network is deleted at once and cannot be undone", () => {
    const onForget = vi.fn();
    render(<ForgetDialog network={network(false)} onCancel={() => {}} onForget={onForget} />);
    const dialog = screen.getByRole("dialog");
    expect(dialog.textContent).toMatch(/right away/);
    expect(dialog.textContent).toMatch(/cannot be undone/);
    expect(onForget).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Forget this network" }));
    expect(onForget).toHaveBeenCalledWith(network(false));
  });

  it("explains the countdown for the network in use, and cancels", () => {
    const onCancel = vi.fn();
    render(<ForgetDialog network={network(true)} onCancel={onCancel} onForget={() => {}} />);
    expect(screen.getByRole("dialog").textContent).toMatch(/undone/);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
  });
});
