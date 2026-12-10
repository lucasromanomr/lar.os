import type { AuthUser } from "@/api/contracts";
import { useEffect } from "react";
import { requestOpenApp } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { useMediaQuery } from "@/design";
import { PwaPrompts } from "@/pwa/PwaPrompts";
import { useServerSettings } from "./common/useServerSettings";
import { Desktop } from "./desktop/Desktop";
import { Handheld } from "./handheld/Handheld";

export type ShellProps = { user: AuthUser; onSignOut: () => void };

/**
 * Windows on a wide screen with a mouse or trackpad, and on a large touch screen such as an
 * iPad in landscape (11" is 1180×820 CSS px, mini 1133×744); full-screen apps on phones, on
 * tablets in portrait and in narrow split views. Decided by size and pointer, never by user agent.
 */
export const DESKTOP_QUERY = "(min-width: 900px) and (pointer: fine), (min-width: 1100px) and (min-height: 700px)";

export function Shell(props: ShellProps) {
  useServerSettings(); // loads the server-wide appearance and name right after sign-in
  useLaunchApp();
  const desktop = useMediaQuery(DESKTOP_QUERY);
  return (
    <>
      {desktop ? <Desktop {...props} /> : <Handheld {...props} />}
      <PwaPrompts />
    </>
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
