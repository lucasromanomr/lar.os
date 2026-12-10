import * as Menu from "@radix-ui/react-dropdown-menu";
import { Info, LogOut, UserRound } from "lucide-react";
import { t } from "../i18n";

type Props = { username: string; onAbout: () => void; onSignOut: () => void };

export function UserMenu({ username, onAbout, onSignOut }: Props) {
  return (
    <Menu.Root>
      <Menu.Trigger className="icon-btn user-btn" aria-label={t("shell.userMenu", { name: username })}>
        <UserRound aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Content className="menu glass" align="end" sideOffset={8} collisionPadding={12}>
          <Menu.Label className="menu-label">{t("shell.signedInAs", { name: username })}</Menu.Label>
          <Menu.Item className="menu-item" onSelect={onAbout}>
            <Info aria-hidden="true" />
            {t("apps.about")}
          </Menu.Item>
          <Menu.Separator className="menu-sep" />
          <Menu.Item className="menu-item" onSelect={onSignOut}>
            <LogOut aria-hidden="true" />
            {t("shell.signOut")}
          </Menu.Item>
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}
