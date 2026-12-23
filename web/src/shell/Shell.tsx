import type { AuthUser } from "@/api/contracts";
import { useEffect } from "react";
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
    if (findApp(id)) requestOpenApp(id);
  }, []);
}
