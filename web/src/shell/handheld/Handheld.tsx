import { useCallback, useEffect, useRef, useState } from "react";
import { useOpenAppRequests } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { GlobalSearch } from "../common/search/GlobalSearch";
import { Wallpaper } from "../common/Wallpaper";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import { AppScreen } from "./AppScreen";
import { HomeScreen } from "./HomeScreen";

/** The iPhone/iPad layout: a home screen of icons, and one app at a time in full screen. */
export function Handheld({ user, onSignOut }: ShellProps) {
  const [openId, setOpenId] = useState<string | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  const summary = useSummary();
  // Remember what opened the app (the icon, or the account menu's button when the menu item
  // itself goes away), and focus it again once the home screen is no longer inert.
  const open = useCallback((id: string, from?: HTMLElement | null) => {
    const active = document.activeElement;
    opener.current = from ?? (active instanceof HTMLElement ? active : null);
    setOpenId(id);
  }, []);
  useEffect(() => {
    if (openId !== null) return;
    opener.current?.focus();
    opener.current = null;
  }, [openId]);
  useOpenAppRequests(open);
  const app = openId ? findApp(openId) : undefined;
  return (
    <>
      <Wallpaper />
      <HomeScreen summary={summary} username={user.username} onOpen={open} onSignOut={onSignOut} hidden={app !== undefined} />
      {app && <AppScreen app={app} onClose={() => setOpenId(null)} />}
      <GlobalSearch openApp={open} signOut={onSignOut} />
    </>
  );
}
