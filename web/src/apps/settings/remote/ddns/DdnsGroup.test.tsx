// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { ddnsMock } from "@/api/mocks/ddns";
import { t } from "@/i18n";
import { DdnsGroup } from "./DdnsGroup";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

function serveMock() {
  setTransport((url, init) => {
    const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
    return Promise.resolve(ddnsMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

describe("DdnsGroup", () => {
  it("shows where the name points, then sets up another one", async () => {
    serveMock();
    render(<DdnsGroup />);
    expect(await screen.findByText(t("settings.remote.ddns.upToDate"))).toBeTruthy();
    expect(screen.getByText("casa-lucas.duckdns.org")).toBeTruthy();
    expect(screen.getByText(/→ 203\.0\.113\.7/)).toBeTruthy();

    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.ddns.edit") })));
    const secret = screen.getByLabelText(t("settings.remote.ddns.token"));
    expect(secret.getAttribute("placeholder")).toBe(t("settings.remote.ddns.keepSecret"));
    fireEvent.change(screen.getByLabelText(t("settings.remote.ddns.subdomain")), { target: { value: "outra" } });
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("common.save") })));
    expect(await screen.findByText(/outra\.duckdns\.org/)).toBeTruthy();
  });

  it("asks for the secret when the provider changes", async () => {
    serveMock();
    render(<DdnsGroup />);
    const edit = await screen.findByRole("button", { name: t("settings.remote.ddns.edit") });
    await act(async () => void fireEvent.click(edit));
    await act(async () => void fireEvent.click(screen.getByRole("radio", { name: "Cloudflare" })));
    await act(async () => void fireEvent.click(screen.getByRole("button", { name: t("common.save") })));
    expect(screen.getByRole("alert").textContent).toBe(t("settings.remote.secret.empty"));
  });
});
