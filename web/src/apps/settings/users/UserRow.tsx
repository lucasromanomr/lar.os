import type { UserDto } from "@/api/generated/UserDto";
import { userAvatarUrl } from "@/api/users";
import { IconButton, ListRow, Menu } from "@/design";
import { Ellipsis } from "@/design/icons";
import { t } from "@/i18n";
import { shownName } from "../account/profileText";
import { UserAvatar } from "../account/UserAvatar";
import { otherRole, roleKey } from "./userText";

type Props = {
  user: UserDto;
  /** The signed-in administrator's own row: no actions, it changes in Account. */
  self: boolean;
  /** Whether their sign-in asks for a code; administrators can turn it off for a lost phone. */
  twoFactor: boolean;
  busy: boolean;
  onRole: () => void;
  onReset: () => void;
  onRemove: () => void;
  onResetTwoFactor: () => void;
  /** Members only: choose the apps they may use. */
  onApps: () => void;
  /** Members only: choose the folders shared with them. */
  onFolders: () => void;
};

/** One account: photo, name, login name and role, with a menu of what an administrator can do. */
export function UserRow({ user, self, twoFactor, busy, onRole, onReset, onRemove, onResetTwoFactor, onApps, onFolders }: Props) {
  const name = shownName(user);
  const roleText = t(roleKey(user.role));
  const base = self ? t("settings.users.you", { role: roleText }) : `${user.username} · ${roleText}`;
  const subtitle = twoFactor ? `${base} · ${t("settings.users.twoFactor")}` : base;
  const items = [
    ...(user.role === "member" ? [
      { label: t("settings.users.apps"), onSelect: onApps },
      { label: t("settings.users.folders"), onSelect: onFolders },
    ] : []),
    { label: t(otherRole(user.role) === "admin" ? "settings.users.makeAdmin" : "settings.users.makeMember"), onSelect: onRole },
    { label: t("settings.users.reset"), onSelect: onReset },
    ...(twoFactor ? [{ label: t("settings.users.twoFactor.reset"), onSelect: onResetTwoFactor }] : []),
    { kind: "separator" as const },
    { label: t("settings.users.remove"), onSelect: onRemove, danger: true },
  ];
  return (
    <ListRow leading={<UserAvatar name={name} url={userAvatarUrl(user)} size={30} />} title={name} subtitle={subtitle}
      trailing={self ? undefined : (
        <Menu align="end" items={items} trigger={
          <IconButton label={t("settings.users.actions", { name })} variant="ghost" disabled={busy}><Ellipsis aria-hidden="true" /></IconButton>
        } />
      )} />
  );
}
