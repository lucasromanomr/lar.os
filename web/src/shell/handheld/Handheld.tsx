import { useCallback, useEffect, useRef, useState } from "react";
import { useOpenAppRequests } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { GlobalSearch } from "../common/search/GlobalSearch";
import { Wallpaper } from "../common/Wallpaper";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import { AppScreen, type ScreenExit } from "./AppScreen";
import { HomeScreen } from "./HomeScreen";

/** The phone layout: a home screen of icons, and one app at a time in full screen. */
export function Handheld({ user, onSignOut }: ShellProps) {
  const [openId, setOpenId] = useState<string | null>(null);
  const [leaving, setLeaving] = useState<ScreenExit>();
  const opener = useRef<HTMLElement | null>(null);
  const summary = useSummary();
  // Remember what opened the app (the icon, or the account menu's button when the menu item
  // itself goes away), and focus it again once the home screen is no longer inert.
  const open = useCallback((id: string, from?: HTMLElement | null) => {
    const active = document.activeElement;
    // Switching apps keeps the original home icon as the return target.
    opener.current ??= from ?? (active instanceof HTMLElement ? active : null);
    setLeaving(undefined);
    setOpenId(id);
  }, []);
  const finish = useCallback(() => setOpenId(null), []);
  const app = openId ? findApp(openId) : undefined;
  const hidden = app !== undefined && !leaving;
  useEffect(() => {
    if (hidden) return;
    opener.current?.focus();
    opener.current = null;
  }, [hidden]);
  useOpenAppRequests(open);
  return (
    <>
      <Wallpaper />
      <HomeScreen summary={summary} username={user.username} onOpen={open} onSignOut={onSignOut} hidden={hidden} />
      {app && <AppScreen key={app.id} app={app} leaving={leaving} onLeave={setLeaving} onClose={finish} />}
      <GlobalSearch openApp={open} signOut={onSignOut} />
    </>
  );
}
