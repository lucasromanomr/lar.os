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

  it("makes Home Assistant and shows its download", async () => {
    useMock();
    render(<VirtualMachines />);
    fireEvent.click(await screen.findByRole("button", { name: "New Machine" }));
    fireEvent.click(await screen.findByRole("button", { name: "Create" }));
    // The mock already runs a machine with the suggested name.
    expect(await screen.findByText("There is already a machine called home-assistant.")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "ha2" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(sent[1]).toContain('POST /api/v1/vms {"name":"ha2"'));
    expect((await screen.findAllByText(/Downloading \d+%/)).length).toBeGreaterThan(0);
  });

  it("shows a failed creation with its reason and clears it", async () => {
    useMock();
    render(<VirtualMachines />);
    fireEvent.click(await screen.findByRole("button", { name: "New Machine" }));
    fireEvent.click(await screen.findByRole("radio", { name: "Installer (ISO)" }));
    fireEvent.change(screen.getByLabelText("ISO path in Files"), { target: { value: "isos/x.iso" } });
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "fail" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    expect(await screen.findByText(/could not be downloaded/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(screen.queryByText("fail")).toBeNull());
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
