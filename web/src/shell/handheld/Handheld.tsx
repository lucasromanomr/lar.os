import { useState } from "react";
import { useOpenAppRequests } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { Wallpaper } from "../common/Wallpaper";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import { AppScreen } from "./AppScreen";
import { HomeScreen } from "./HomeScreen";

/** The iPhone/iPad layout: a home screen of icons, and one app at a time in full screen. */
export function Handheld({ user, onSignOut }: ShellProps) {
  const [openId, setOpenId] = useState<string | null>(null);
  const summary = useSummary();
  useOpenAppRequests(setOpenId);
  const app = openId ? findApp(openId) : undefined;
  return (
    <>
      <Wallpaper />
      <HomeScreen summary={summary} username={user.username} onOpen={setOpenId} onSignOut={onSignOut} hidden={app !== undefined} />
      {app && <AppScreen app={app} onClose={() => setOpenId(null)} />}
    </>
  );
}
