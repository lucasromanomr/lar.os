// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { DisconnectCloudflareDialog } from "./DisconnectCloudflareDialog";

const tunnel: TunnelDto = { configured: true, tunnelId: "example", tunnelName: "Example", accountName: "Home account", connector: "running",
  apiTokenConfigured: true, credential: "oauth", reconnectNeeded: false, oauthAvailable: true, connections: 1, createdByLaros: true };

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

function draw(next: Partial<TunnelDto> = {}) {
  const callbacks = { onClose: vi.fn(), onRemoved: vi.fn(), onChanged: vi.fn() };
  render(<DisconnectCloudflareDialog tunnel={{ ...tunnel, ...next }} {...callbacks} />);
  return callbacks;
}

it("keeps Cloudflare deletion off by default and retries only forgetting the OAuth sign-in", async () => {
  const remove = vi.spyOn(cloudflareApi, "removeTunnel").mockResolvedValue(undefined);
  const forget = vi.spyOn(cloudflareApi, "forgetOAuth").mockRejectedValueOnce(new Error()).mockResolvedValueOnce(undefined);
  const { onClose, onRemoved } = draw();
  expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("false");
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.disconnect") }));
  expect(await screen.findByText(t("cloudflareConnect.partialDisconnect"))).toBeTruthy();
  expect(remove).toHaveBeenCalledExactlyOnceWith(false);
  expect(remove.mock.invocationCallOrder[0]).toBeLessThan(forget.mock.invocationCallOrder[0] ?? 0);
  expect(onRemoved).toHaveBeenCalledOnce();
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
  await waitFor(() => expect(onClose).toHaveBeenCalledOnce());
  expect(remove).toHaveBeenCalledOnce();
  expect(forget).toHaveBeenCalledTimes(2);
});

it("shows the app-address conflict and preserves the OAuth connection when removal fails", async () => {
  const remove = vi.spyOn(cloudflareApi, "removeTunnel").mockRejectedValue(new ApiError(409, "app_addresses_tunnel_in_use", "ignored"));
  const forget = vi.spyOn(cloudflareApi, "forgetOAuth");
  const { onRemoved } = draw();
  fireEvent.click(screen.getByRole("switch"));
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.disconnect") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("errors.appAddressesTunnelInUse"));
  expect(remove).toHaveBeenCalledExactlyOnceWith(true);
  expect(forget).not.toHaveBeenCalled();
  expect(onRemoved).not.toHaveBeenCalled();
});

it("explains that a pasted key stays saved and hides remote removal for a reused tunnel", async () => {
  const remove = vi.spyOn(cloudflareApi, "removeTunnel").mockResolvedValue(undefined);
  const forget = vi.spyOn(cloudflareApi, "forgetOAuth");
  draw({ credential: "apiKey", createdByLaros: false });
  expect(screen.queryByRole("switch")).toBeNull();
  expect(screen.getByText(t("cloudflareConnect.keepKey"))).toBeTruthy();
  expect(screen.getByRole("link", { name: t("cloudflareConnect.manageKeys") }).getAttribute("href")).toBe("https://dash.cloudflare.com/?to=/:account/api-tokens");
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.disconnect") }));
  await waitFor(() => expect(remove).toHaveBeenCalledExactlyOnceWith(false));
  expect(forget).not.toHaveBeenCalled();
});

it("identifies the failed DNS record and leaves the tunnel and sign-in alone", async () => {
  const host = "notes.example.com";
  vi.spyOn(cloudflareApi, "removeTunnel").mockRejectedValue(new ApiError(503, "cloudflare_tunnel_dns_delete_failed", "ignored", { host }));
  const forget = vi.spyOn(cloudflareApi, "forgetOAuth");
  const { onRemoved } = draw();
  fireEvent.click(screen.getByRole("switch"));
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.disconnect") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("errors.cloudflareTunnelDnsDeleteFailed", { host }));
  expect(forget).not.toHaveBeenCalled();
  expect(onRemoved).not.toHaveBeenCalled();
});
