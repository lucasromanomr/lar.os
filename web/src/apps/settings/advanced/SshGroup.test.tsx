// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { sshMock } from "@/api/mocks/ssh";
import { SshGroup } from "./SshGroup";

const sent: unknown[] = [];

function useMock() {
  setTransport((url, init) => {
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    if (body) sent.push(body);
    return Promise.resolve(sshMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

afterEach(() => {
  sent.length = 0;
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("SshGroup", () => {
  it("asks before turning SSH off and keeps the tailnet choice", async () => {
    useMock();
    render(<SshGroup />);
    const server = await screen.findByRole("switch", { name: "Remote login (SSH)" });
    await waitFor(() => expect((server as HTMLInputElement).checked).toBe(true));
    fireEvent.click(server);
    fireEvent.click(await screen.findByRole("button", { name: "Turn off" }));
    await waitFor(() => expect((server as HTMLInputElement).checked).toBe(false));
    expect(sent).toEqual([{ enabled: false, tailnetOnly: false }]);
  });

  it("limits SSH to the tailnet", async () => {
    useMock();
    render(<SshGroup />);
    const only = await screen.findByRole("switch", { name: "Only over Tailscale" });
    await waitFor(() => expect((only as HTMLInputElement).disabled).toBe(false));
    fireEvent.click(only);
    await waitFor(() => expect((only as HTMLInputElement).checked).toBe(true));
  });

  it("says so when the server cannot be read", async () => {
    setTransport(() => Promise.reject(new Error("offline")));
    render(<SshGroup />);
    expect(await screen.findByText("Could not read the SSH server.")).toBeTruthy();
  });
});
