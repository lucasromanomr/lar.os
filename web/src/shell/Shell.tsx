import type { AuthUser } from "@/api/contracts";
import { useMediaQuery } from "@/design";
import { useServerSettings } from "./common/useServerSettings";
import { Desktop } from "./desktop/Desktop";
import { Handheld } from "./handheld/Handheld";

export type ShellProps = { user: AuthUser; onSignOut: () => void };

/** Windows on a wide screen with a mouse or trackpad; full-screen apps on phones and tablets. */
export const DESKTOP_QUERY = "(min-width: 900px) and (pointer: fine)";

export function Shell(props: ShellProps) {
  useServerSettings(); // loads the server-wide appearance and name right after sign-in
  return useMediaQuery(DESKTOP_QUERY) ? <Desktop {...props} /> : <Handheld {...props} />;
}
