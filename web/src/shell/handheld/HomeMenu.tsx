import { Info, Link2, LogOut, Moon, Pencil, Settings, Sun, SunMoon } from "@/design/icons";
import { useRef } from "react";
import { Menu, useAppearance } from "@/design";
import { t } from "@/i18n";
import styles from "./Handheld.module.css";

type Props = { username: string; onOpen: (id: string, from?: HTMLElement | null) => void; onSignOut: () => void; onAddLink: () => void; onEditHome: () => void };

/** Round avatar with the account initial; opens settings, theme and sign-out. */
export function HomeMenu({ username, onOpen, onSignOut, onAddLink, onEditHome }: Props) {
  const [appearance, setAppearance] = useAppearance();
  // The menu item is gone once the app is open, so the button that opened the menu takes focus back.
  const trigger = useRef<HTMLButtonElement>(null);
  return (
    <Menu
      align="end"
      trigger={
        <button ref={trigger} type="button" className={styles.avatar} aria-label={t("shell.account", { user: username })}>
          {username.slice(0, 1).toUpperCase()}
        </button>
      }
      items={[
        { label: t("apps.settings"), icon: <Settings />, onSelect: () => onOpen("settings", trigger.current) },
        { label: t("apps.about"), icon: <Info />, onSelect: () => onOpen("about", trigger.current) },
        { label: t("links.add"), icon: <Link2 />, onSelect: onAddLink },
        { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
        { kind: "separator" },
        { label: t("settings.theme.auto"), icon: <SunMoon />, checked: appearance.theme === "auto", onSelect: () => setAppearance({ theme: "auto" }) },
        { label: t("settings.theme.light"), icon: <Sun />, checked: appearance.theme === "light", onSelect: () => setAppearance({ theme: "light" }) },
        { label: t("settings.theme.dark"), icon: <Moon />, checked: appearance.theme === "dark", onSelect: () => setAppearance({ theme: "dark" }) },
        { kind: "separator" },
        { label: t("shell.signOut", { user: username }), icon: <LogOut />, danger: true, onSelect: onSignOut },
      ]}
    />
  );
}
