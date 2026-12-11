// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { upsMock } from "@/api/mocks/ups";
import { t } from "@/i18n";
import { UpsGroup } from "./UpsGroup";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("UpsGroup", () => {
  it("shows the UPS and turns the shutdown off", async () => {
    setTransport((url, init) => {
      const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
      return Promise.resolve(upsMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
    });
    render(<UpsGroup />);
    expect(await screen.findByText("APC Back-UPS ES 700G")).toBeTruthy();
    expect(screen.getByText(t("settings.energy.ups.onMains"))).toBeTruthy();
    expect(screen.getByText(/100% charged · about 31 min · load 14%/)).toBeTruthy();
    expect(screen.getByLabelText(t("settings.energy.ups.shutdownAt"))).toBeTruthy();
    await act(async () => void fireEvent.click(screen.getByRole("switch", { name: t("settings.energy.ups.shutdown") })));
    expect(screen.queryByLabelText(t("settings.energy.ups.shutdownAt"))).toBeNull();
  });

  it("offers the setup when NUT is missing", async () => {
    setTransport(() => Promise.resolve(new Response(JSON.stringify({ nut: "missing", ups: null, settings: { shutdown: true, shutdownAt: 30 } }))));
    render(<UpsGroup />);
    expect(await screen.findByRole("button", { name: t("settings.energy.ups.setUp") })).toBeTruthy();
    expect(screen.getByText(t("settings.energy.ups.missing"))).toBeTruthy();
  });
});
