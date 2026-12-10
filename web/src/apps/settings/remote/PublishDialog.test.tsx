// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { RouteDto } from "@/api/generated/RouteDto";
import { type MessageKey, t } from "@/i18n";
import { PublishDialog } from "./PublishDialog";
import { attempt } from "./attempt";

const photos: RouteDto = { id: 4, hostname: "photos.home.lan", target: "http://127.0.0.1:2283", gate: true, appId: "immich", enabled: true };

function open(onSave = vi.fn(async () => null as MessageKey | null)) {
  render(<PublishDialog routes={[photos]} onCancel={vi.fn()} onSave={onSave} />);
  const name = (value: string) => fireEvent.change(screen.getByLabelText(t("settings.remote.publications.name")), { target: { value } });
  const pick = (value: string) => fireEvent.change(screen.getByLabelText(t("settings.remote.publications.opens")), { target: { value } });
  const publish = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.remote.publish") })));
  return { name, pick, publish, onSave };
}

describe("PublishDialog", () => {
  it("refuses a name that is not a full domain before publishing anything", async () => {
    const { name, publish, onSave } = open();
    name("photos");
    await publish();
    expect(screen.getByText(t("settings.remote.domain.invalid"))).toBeTruthy();
    name("bad_name.example.com");
    await publish();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("publishes LarOS itself under the cleaned-up name", async () => {
    const { name, publish, onSave } = open();
    name("  Home.Example.COM. ");
    await publish();
    expect(onSave).toHaveBeenCalledWith({ hostname: "home.example.com", routeId: null });
  });

  it("publishes one app by its route, and shows why it failed", async () => {
    const onSave = vi.fn(async () => "settings.error.conflict" as MessageKey | null);
    const { name, pick, publish } = open(onSave);
    name("photos.example.com");
    pick("4");
    expect(screen.getByText(t("settings.remote.publications.appHint"))).toBeTruthy();
    await publish();
    expect(onSave).toHaveBeenCalledWith({ hostname: "photos.example.com", routeId: 4 });
    expect(screen.getByRole("alert").textContent).toBe(t("settings.error.conflict"));
  });
});

describe("attempt", () => {
  it("answers null on success and a message key instead of rejecting", async () => {
    await expect(attempt(async () => {})).resolves.toBeNull();
    await expect(attempt(async () => Promise.reject(new ApiError(409, "conflict", "taken")))).resolves.toBe("settings.error.conflict");
    await expect(attempt(async () => Promise.reject(new Error("boom")))).resolves.toBe("settings.error.generic");
  });
});
