// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { FactoryResetDialog } from "./FactoryResetDialog";
import { FactoryResetGroup } from "./FactoryResetGroup";

afterEach(() => {
  setTransport(() => Promise.reject(new Error("no network in tests")));
  vi.useRealTimers();
});

function typePassword(value: string) {
  fireEvent.change(screen.getByLabelText("Password"), { target: { value } });
  fireEvent.click(screen.getByRole("button", { name: "Erase and restart" }));
}

describe("FactoryResetGroup", () => {
  it("asks for the password before anything is sent", async () => {
    const sent: string[] = [];
    setTransport((url) => {
      sent.push(url);
      return Promise.reject(new Error("offline"));
    });
    render(<FactoryResetGroup />);
    fireEvent.click(screen.getByRole("button", { name: "Erase…" }));
    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Erase and restart" }) as HTMLButtonElement).disabled).toBe(true);
    expect(sent).toEqual([]);
  });

  it("shows a wrong password in words and stays open", async () => {
    setTransport(() => Promise.resolve(Response.json(
      { error: "wrong", code: "factory_reset_wrong_password" }, { status: 400 })));
    render(<FactoryResetDialog onClose={() => {}} />);
    typePassword("nope");
    expect(await screen.findByText("That password is not right.")).toBeTruthy();
  });

  it("can erase the copy of the old settings too", async () => {
    const bodies: unknown[] = [];
    setTransport((url, init) => {
      if (url !== "/api/v1/factory-reset") return Promise.reject(new Error("down"));
      bodies.push(JSON.parse(String(init?.body)));
      return Promise.resolve(Response.json({ backup: null }, { status: 202 }));
    });
    render(<FactoryResetDialog onClose={() => {}} />);
    fireEvent.click(screen.getByRole("switch", { name: "Also erase the backup" }));
    typePassword("correct horse");
    expect(await screen.findByText(/No copy of the old settings is kept/)).toBeTruthy();
    expect(bodies).toEqual([{ password: "correct horse", eraseBackup: true }]);
  });

  it("sends the password, waits for the restart and then goes back", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const bodies: unknown[] = [];
    let statusChecks = 0;
    setTransport((url, init) => {
      if (url === "/api/v1/factory-reset") {
        bodies.push(JSON.parse(String(init?.body)));
        return Promise.resolve(Response.json({ backup: "factory-reset-x" }, { status: 202 }));
      }
      // The server goes away once, then answers again.
      return statusChecks++ === 0 ? Promise.reject(new Error("down")) : Promise.resolve(Response.json({ setupRequired: true }));
    });
    const back = vi.fn();
    render(<FactoryResetDialog onClose={() => {}} onBack={back} />);
    typePassword("correct horse");
    expect(await screen.findByText(/backups\/factory-reset-x/)).toBeTruthy();
    expect(bodies).toEqual([{ password: "correct horse", eraseBackup: false }]);
    await vi.advanceTimersByTimeAsync(5000);
    await waitFor(() => expect(back).toHaveBeenCalledOnce());
  });
});
