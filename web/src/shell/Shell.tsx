import type { AuthUser } from "@/api/contracts";
import { useContext, useEffect, useRef } from "react";
import { openSettingsPage } from "@/apps/settings/navigation";
import { CloudflareReturnContext } from "@/apps/settings/remote/cloudflare/connectionResult";
import { requestOpenApp } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { UpdateProgressProvider } from "@/lib/updateProgress/UpdateProgressProvider";
import { PublicAppNotice } from "@/lib/PublicAppNotice";
import { PwaPrompts } from "@/pwa/PwaPrompts";
import { ApprovalPrompt } from "./common/approvals/ApprovalPrompt";
import { ShellToasts } from "./common/notifications/ShellToasts";
import { ActivityProvider } from "./common/notifications/ActivityProvider";
import { AppIconsProvider } from "./common/presence/useAppIcons";
import { useServerSettings } from "./common/useServerSettings";
import { Desktop } from "./desktop/Desktop";
import { Handheld } from "./handheld/Handheld";
import { useDesktopShell } from "./useDesktopShell";

export type ShellProps = { user: AuthUser; onSignOut: () => void };

export function Shell(props: ShellProps) {
  useServerSettings(); // loads the server-wide appearance and name right after sign-in
  useLaunchApp();
  useCloudflareSettings();
  const desktop = useDesktopShell();
  const content = (
    <AppIconsProvider key={props.user.username}>
      {desktop ? <Desktop {...props} /> : <Handheld {...props} />}
      <PwaPrompts />
      <ApprovalPrompt />
      <PublicAppNotice />
    </AppIconsProvider>
  );
  return (
    <ShellToasts key={props.user.username}>
      {props.user.role === "admin" ? (
        <UpdateProgressProvider>
          <ActivityProvider>{content}</ActivityProvider>
        </UpdateProgressProvider>
      ) : content}
    </ShellToasts>
  );
}

/**
 * Home screen shortcuts of the installed app (manifest `shortcuts`) open `/?open=<app>`: open
 * that app once the shell is up, then drop the parameter so a reload does not repeat it.
 */
function useLaunchApp(): void {
  useEffect(() => {
    const url = new URL(window.location.href);
    const id = url.searchParams.get("open");
    if (!id) return;
    url.searchParams.delete("open");
    window.history.replaceState(null, "", url);
    if (id === "settings" && url.hash === "#settings.remote.publications") {
      openSettingsPage("remote", "settings.remote.publications");
    } else if (id === "settings" && import.meta.env.VITE_MOCK === "1" && url.searchParams.has("mockCloudflare")) {
      const addresses = url.searchParams.get("mockCloudflare")?.startsWith("addresses-");
      openSettingsPage("remote", addresses ? "appAddresses.title" : undefined);
    }
    if (findApp(id)) requestOpenApp(id);
  }, []);
}

// App-opening subscribers are in the mounted desktop or handheld shell.
function useCloudflareSettings(): void {
  const { result } = useContext(CloudflareReturnContext);
  const requested = useRef(false);
  useEffect(() => {
    if (!result) {
      requested.current = false;
      return;
    }
    if (requested.current) return;
    requested.current = true;
    openSettingsPage("remote");
    requestOpenApp("settings");
  }, [result]);
}
