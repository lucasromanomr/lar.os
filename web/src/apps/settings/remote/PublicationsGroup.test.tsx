// @vitest-environment happy-dom
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { PublicationsGroup } from "./PublicationsGroup";

const publication: PublicationDto = { id: 1, hostname: "notes.example.com", url: "https://notes.example.com", routeId: 1, createdRoute: true, createdDnsRecord: true };
const tunnel: TunnelDto = { configured: true, tunnelId: "example", tunnelName: null, accountName: null, connector: "running",
  apiTokenConfigured: true, credential: "apiKey", reconnectNeeded: false, oauthAvailable: false, connections: null, createdByLaros: true };
const rowAction = () => screen.findByRole("button", { name: t("settings.remote.unpublishNamed", { name: publication.hostname }) });
const confirmAction = (dialog: HTMLElement) => within(dialog).queryByRole("button", { name: t("settings.remote.unpublishConfirm") });

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("marks the app missing only after a successful route lookup", async () => {
  vi.spyOn(cloudflareApi, "publications").mockResolvedValue([publication]);
  const { rerender } = render(<PublicationsGroup routes={null} tunnel={tunnel} />);
  expect(await screen.findByText(t("settings.remote.publications.appUnknown"))).toBeTruthy();
  expect(screen.queryByText(t("settings.remote.publications.appMissing"))).toBeNull();
  rerender(<PublicationsGroup routes={[]} tunnel={tunnel} />);
  expect(screen.getByText(t("settings.remote.publications.appMissing"))).toBeTruthy();
});

it("waits for confirmation and explains what happens to a reused record", async () => {
  const user = userEvent.setup();
  const read = vi.spyOn(cloudflareApi, "publications").mockResolvedValueOnce([{ ...publication, createdDnsRecord: false }]).mockResolvedValue([]);
  const remove = vi.spyOn(cloudflareApi, "unpublish").mockResolvedValue(undefined);
  const onChanged = vi.fn();
  render(<PublicationsGroup routes={[]} tunnel={tunnel} onChanged={onChanged} />);
  await user.click(await rowAction());
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(t("settings.remote.unpublishReusedDns"))).toBeTruthy();
  expect(within(dialog).getByText(t("settings.remote.unpublishRule"))).toBeTruthy();
  expect(within(dialog).getByText(t("settings.remote.unpublishOwnedRoute"))).toBeTruthy();
  expect(remove).not.toHaveBeenCalled();
  await user.click(within(dialog).getByRole("button", { name: t("common.cancel") }));
  expect(remove).not.toHaveBeenCalled();
  await user.click(await rowAction());
  await user.click(confirmAction(screen.getByRole("dialog"))!);
  await waitFor(() => expect(onChanged).toHaveBeenCalledOnce());
  expect(remove).toHaveBeenCalledExactlyOnceWith(publication.id);
  expect(read).toHaveBeenCalledTimes(2);
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("allows local removal without a credential even after disconnecting", async () => {
  const user = userEvent.setup();
  vi.spyOn(cloudflareApi, "publications").mockResolvedValueOnce([publication]).mockResolvedValue([]);
  const remove = vi.spyOn(cloudflareApi, "unpublish").mockResolvedValue(undefined);
  render(<PublicationsGroup routes={[]} tunnel={{ ...tunnel, configured: false, credential: "none", apiTokenConfigured: false }} />);
  await user.click(await rowAction());
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(t("settings.remote.unpublishNoCredential"))).toBeTruthy();
  await user.click(confirmAction(dialog)!);
  expect(remove).toHaveBeenCalledExactlyOnceWith(publication.id);
});

it("requires signing in again when reconnection is needed", async () => {
  vi.spyOn(cloudflareApi, "publications").mockResolvedValue([publication]);
  const remove = vi.spyOn(cloudflareApi, "unpublish");
  render(<PublicationsGroup routes={[]} tunnel={{ ...tunnel, credential: "oauth", reconnectNeeded: true }} />);
  await userEvent.setup().click(await rowAction());
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(t("settings.remote.unpublishReconnect"))).toBeTruthy();
  expect(confirmAction(dialog)).toBeNull();
  expect(remove).not.toHaveBeenCalled();
});

it("keeps the confirmation open and shows the translated server error", async () => {
  const user = userEvent.setup();
  vi.spyOn(cloudflareApi, "publications").mockResolvedValue([publication]);
  vi.spyOn(cloudflareApi, "unpublish").mockRejectedValue(new ApiError(503, "cloudflare_unreachable", "internal detail"));
  render(<PublicationsGroup routes={[]} tunnel={tunnel} />);
  await user.click(await rowAction());
  const dialog = screen.getByRole("dialog");
  await user.click(confirmAction(dialog)!);
  expect((await within(dialog).findByRole("alert")).textContent).toBe(t("errors.cloudflareUnreachable"));
});
