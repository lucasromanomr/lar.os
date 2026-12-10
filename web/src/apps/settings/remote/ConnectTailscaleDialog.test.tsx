// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ConnectTailscaleDialog } from "./ConnectTailscaleDialog";
import { TAILSCALE_KEYS_URL } from "./status";

describe("ConnectTailscaleDialog", () => {
  it("links straight to Tailscale's keys page in a new tab", () => {
    render(<ConnectTailscaleDialog onCancel={() => {}} onConnect={() => Promise.resolve(null)} />);
    const link = screen.getByRole("link", { name: /Open Tailscale keys/ });
    expect(link.getAttribute("href")).toBe(TAILSCALE_KEYS_URL);
    expect(link.getAttribute("target")).toBe("_blank");
    expect(link.getAttribute("rel")).toContain("noopener");
  });

  it("refuses something that is not an auth key and sends a real one", async () => {
    const onConnect = vi.fn(() => Promise.resolve(null));
    render(<ConnectTailscaleDialog onCancel={() => {}} onConnect={onConnect} />);
    const field = screen.getByLabelText("Auth key (optional)");
    fireEvent.change(field, { target: { value: "hello" } });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(await screen.findByText("That is not an auth key. It starts with tskey- and has no spaces.")).toBeTruthy();
    expect(onConnect).not.toHaveBeenCalled();

    fireEvent.change(field, { target: { value: "tskey-auth-k123-abc" } });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await waitFor(() => expect(onConnect).toHaveBeenCalledWith(expect.objectContaining({ authKey: "tskey-auth-k123-abc" })));
  });
});
