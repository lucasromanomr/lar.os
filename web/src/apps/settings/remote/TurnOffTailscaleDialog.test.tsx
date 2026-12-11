// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { TailscaleSettingsDto } from "@/api/generated/TailscaleSettingsDto";
import { TurnOffTailscaleDialog } from "./TurnOffTailscaleDialog";

vi.mock("@/api/remoteAccess", () => ({
  tailscaleApi: {
    exposures: () => Promise.resolve([
      { id: 1, routeId: 1, mode: "tailnet", port: 8443, active: true },
      { id: 2, routeId: 2, mode: "funnel", port: 10000, active: true },
    ]),
  },
}));

const kept: TailscaleSettingsDto = {
  saved: true, hasKey: true, hostname: "laros", ssh: false, exitNode: false, advertiseLan: false, sshNeedsTailnet: false,
};

describe("TurnOffTailscaleDialog", () => {
  it("says the key is kept, warns about published apps and turns off", async () => {
    const onConfirm = vi.fn(() => Promise.resolve(null));
    render(<TurnOffTailscaleDialog settings={kept} onCancel={() => {}} onConfirm={onConfirm} />);
    expect(screen.getByText(/keeps your options and the auth key/)).toBeTruthy();
    expect(await screen.findByText("Apps published on Tailscale (2) stop answering until it is back on.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Turn off" }));
    await waitFor(() => expect(onConfirm).toHaveBeenCalledOnce());
  });

  it("can't turn off while SSH only takes the tailnet", () => {
    const onConfirm = vi.fn(() => Promise.resolve(null));
    render(<TurnOffTailscaleDialog settings={{ ...kept, sshNeedsTailnet: true }} onCancel={() => {}} onConfirm={onConfirm} />);
    expect(screen.getByRole("alert").textContent).toContain("Only over Tailscale");
    const button = screen.getByRole("button", { name: "Turn off" });
    expect(button.hasAttribute("disabled")).toBe(true);
    fireEvent.click(button);
    expect(onConfirm).not.toHaveBeenCalled();
  });
});
