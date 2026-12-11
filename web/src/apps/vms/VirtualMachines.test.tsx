// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { vmsMock } from "@/api/mocks/vms";
import { VirtualMachines } from "./VirtualMachines";

const sent: string[] = [];

function useMock() {
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    if (method !== "GET") sent.push(`${method} ${url}${body ? ` ${JSON.stringify(body)}` : ""}`);
    return Promise.resolve(vmsMock(method, new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

afterEach(() => {
  sent.length = 0;
  sessionStorage.clear();
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("VirtualMachines", () => {
  it("lists machines and starts a stopped one", async () => {
    useMock();
    render(<VirtualMachines />);
    expect(await screen.findByText("home-assistant")).toBeTruthy();
    fireEvent.click(await screen.findByRole("button", { name: "Start" }));
    await waitFor(() => expect(sent).toEqual(['POST /api/v1/vms/debian/power {"action":"start"}']));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Start" })).toBeNull());
  });

  it("shows what is missing on a host without the packages", async () => {
    useMock();
    sessionStorage.setItem("lar.mock.vms", "missing");
    render(<VirtualMachines />);
    expect(await screen.findByText("This server cannot run virtual machines yet")).toBeTruthy();
    expect(screen.getByText("libvirt is not installed")).toBeTruthy();
    expect(screen.getByText(/qemu-efi-aarch64/)).toBeTruthy();
    expect(screen.queryByText("home-assistant")).toBeNull();
  });

  it("says so when the list cannot be read", async () => {
    setTransport(() => Promise.reject(new Error("offline")));
    render(<VirtualMachines />);
    expect(await screen.findByText("Could not read the virtual machines.")).toBeTruthy();
  });
});
