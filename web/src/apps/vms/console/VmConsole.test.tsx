// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { VmConsole } from "./VmConsole";

const clients: FakeRfb[] = [];

class FakeRfb extends EventTarget {
  scaleViewport = false;
  resizeSession = false;
  background = "";
  focusOnClick = true;
  readonly url: string;
  disconnect = vi.fn();
  sendCtrlAltDel = vi.fn();
  focus = vi.fn();
  constructor(_target: HTMLElement, url: string) {
    super();
    this.url = url;
    clients.push(this);
  }
}

vi.mock("@novnc/novnc", () => ({ default: FakeRfb }));

afterEach(() => {
  clients.length = 0;
});

describe("VmConsole", () => {
  it("connects to the machine's screen and sends Ctrl+Alt+Del", async () => {
    render(<VmConsole name="home-assistant" onBack={() => {}} />);
    expect(screen.getByText("Connecting to the screen…")).toBeTruthy();
    await vi.waitFor(() => expect(clients).toHaveLength(1));
    const client = clients[0]!;
    expect(client.url).toMatch(/\/api\/v1\/vms\/home-assistant\/console$/);
    expect(client.scaleViewport).toBe(true);
    act(() => void client.dispatchEvent(new Event("connect")));
    expect(screen.queryByText("Connecting to the screen…")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Ctrl+Alt+Del" }));
    expect(client.sendCtrlAltDel).toHaveBeenCalled();
  });

  it("offers to reconnect after a failure and closes on leaving", async () => {
    const onBack = vi.fn();
    const { unmount } = render(<VmConsole name="debian" onBack={onBack} />);
    await vi.waitFor(() => expect(clients).toHaveLength(1));
    act(() => void clients[0]!.dispatchEvent(new CustomEvent("disconnect", { detail: { clean: false } })));
    expect(screen.getByText("Could not show the screen")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Reconnect" }));
    expect(clients[0]!.disconnect).toHaveBeenCalled();
    await vi.waitFor(() => expect(clients).toHaveLength(2));
    fireEvent.click(screen.getByRole("button", { name: "Back to machines" }));
    expect(onBack).toHaveBeenCalled();
    unmount();
    expect(clients[1]!.disconnect).toHaveBeenCalled();
  });
});
