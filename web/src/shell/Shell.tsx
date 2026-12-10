import { useEffect, useState } from "react";
import { api } from "../api/client";
import type { AuthUser } from "../api/contracts";
import { Desktop } from "./Desktop";
import { Handheld } from "./Handheld";
import { useMediaQuery } from "./useMediaQuery";

export type ShellProps = { user: AuthUser; hostname: string; onSignOut: () => void };

/** Windows on a wide screen with a mouse; full-screen apps on phones and tablets. */
export const DESKTOP_QUERY = "(min-width: 900px) and (pointer: fine)";

export function Shell({ user, onSignOut }: { user: AuthUser; onSignOut: () => void }) {
  const desktop = useMediaQuery(DESKTOP_QUERY);
  const [hostname, setHostname] = useState("");

  useEffect(() => {
    api.summary().then((s) => setHostname(s.hostname), () => {});
  }, []);

  const props = { user, hostname, onSignOut };
  return desktop ? <Desktop {...props} /> : <Handheld {...props} />;
}
