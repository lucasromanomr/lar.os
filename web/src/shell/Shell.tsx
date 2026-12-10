import type { AuthUser } from "@/api/contracts";
import { useMediaQuery } from "@/design";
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
  return useMediaQuery(DESKTOP_QUERY) ? <Desktop {...props} /> : <Handheld {...props} />;
}
