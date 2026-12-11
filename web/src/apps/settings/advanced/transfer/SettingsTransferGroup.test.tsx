// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { MOCK_TRANSFER_PASSWORD, settingsTransferMock } from "@/api/mocks/settingsTransfer";
import { t } from "@/i18n";
import { ImportSettingsDialog } from "./ImportSettingsDialog";
import { SettingsTransferGroup } from "./SettingsTransferGroup";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

function serveMock() {
  setTransport((url, init) => {
    const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
    return Promise.resolve(settingsTransferMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("SettingsTransferGroup", () => {
  it("checks the repeated password and the server's rule before saving", async () => {
    serveMock();
    render(<SettingsTransferGroup />);
    fireEvent.click(screen.getByRole("button", { name: t("settings.advanced.transfer.export") }));
    type(t("settings.advanced.transfer.password"), "short");
    type(t("settings.advanced.transfer.repeat"), "shorter");
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.advanced.transfer.save") })));
    expect(screen.getByText(t("settings.advanced.transfer.mismatch"))).toBeTruthy();
    type(t("settings.advanced.transfer.repeat"), "short");
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.advanced.transfer.save") })));
    expect(await screen.findByText(t("errors.settingsTransferPasswordShort", { min: 8 }))).toBeTruthy();
  });

  it("imports with the right password and waits for the restart", async () => {
    serveMock();
    render(<ImportSettingsDialog onClose={vi.fn()} />);
    const file = new File([new Uint8Array([1, 2, 3])], "casa.larsettings");
    fireEvent.change(screen.getByLabelText(t("settings.advanced.transfer.choose")), { target: { files: [file] } });
    expect(screen.getByText("casa.larsettings")).toBeTruthy();
    type(t("settings.advanced.transfer.filePassword"), "wrong one");
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.advanced.transfer.replace") })));
    expect(await screen.findByText(t("errors.settingsTransferWrongPassword"))).toBeTruthy();
    type(t("settings.advanced.transfer.filePassword"), MOCK_TRANSFER_PASSWORD);
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.advanced.transfer.replace") })));
    expect((await screen.findAllByText(t("settings.advanced.transfer.restarting"))).length).toBeGreaterThan(0);
  });
});
