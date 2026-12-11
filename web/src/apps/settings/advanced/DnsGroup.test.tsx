// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { dnsMock } from "@/api/mocks/dns";
import { DnsGroup } from "./DnsGroup";

function useMock() {
  setTransport((url, init) => {
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    return Promise.resolve(dnsMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("DnsGroup", () => {
  it("shows the servers in use", async () => {
    useMock();
    render(<DnsGroup />);
    expect(await screen.findByText("In use: 192.168.8.1")).toBeTruthy();
  });

  it("saves a custom list and shows why a silent server is refused", async () => {
    useMock();
    render(<DnsGroup />);
    await screen.findByText("In use: 192.168.8.1");
    fireEvent.change(screen.getByLabelText("DNS servers"), { target: { value: "custom" } });
    const field = await screen.findByLabelText("DNS server addresses");
    fireEvent.change(field, { target: { value: "192.168.8.9" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("192.168.8.9 did not answer a DNS question, so nothing was changed.")).toBeTruthy();
    fireEvent.change(field, { target: { value: "192.168.8.2, 9.9.9.9" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.getByText("In use: 192.168.8.2, 9.9.9.9")).toBeTruthy());
  });

  it("says so when the settings cannot be read", async () => {
    setTransport(() => Promise.reject(new Error("offline")));
    render(<DnsGroup />);
    expect(await screen.findByText("Could not read the DNS settings.")).toBeTruthy();
  });
});
