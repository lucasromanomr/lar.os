import { MemberSpace } from "./MemberSpace";
import { AccessGroups } from "./AccessGroups";
import { useCallback, useState } from "react";
import type { UserDto } from "@/api/generated/UserDto";
import { twoFactorApi } from "@/api/twoFactor";
import { usersApi } from "@/api/users";
import { AppIcon, Button, Dialog, ListGroup, ListRow } from "@/design";
import { UserPlus } from "@/design/icons";
import { locale, t } from "@/i18n";
import { useProfile } from "../account/profileStore";
import { shownName } from "../account/profileText";
import shared from "../Settings.module.css";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { AppAccessDialog } from "./AppAccessDialog";
import { NewUserDialog } from "./NewUserDialog";
import { ResetPasswordDialog } from "./ResetPasswordDialog";
import { SharedFoldersDialog } from "./SharedFoldersDialog";
import { UserRow } from "./UserRow";
import { otherRole, sortUsers } from "./userText";

type Open = { kind: "add" } | { kind: "reset" | "remove" | "twoFactor" | "apps" | "folders"; user: UserDto } | null;

/** Users: the accounts of the server, for administrators to add, promote, reset and remove. */
export function UsersPage() {
  const users = useResource(useCallback(() => usersApi.list(), []));
  const twoFactor = useResource(useCallback(() => twoFactorApi.users(), []));
  const me = useProfile();
  const action = useAction();
  const [open, setOpen] = useState<Open>(null);
  const close = () => setOpen(null);
  const setRole = (user: UserDto) => void action.run(`role:${user.id}`, async () => {
    const role = otherRole(user.role);
    await usersApi.setRole(user.id, role);
    users.set((list) => list?.map((u) => (u.id === user.id ? { ...u, role } : u)) ?? null);
  });
  const remove = (user: UserDto) => {
    close();
    void action.run(`remove:${user.id}`, async () => {
      await usersApi.remove(user.id);
      users.set((list) => list?.filter((u) => u.id !== user.id) ?? null);
    });
  };
  const resetTwoFactor = (user: UserDto) => {
    close();
    void action.run(`2fa:${user.id}`, async () => {
      await twoFactorApi.reset(user.id);
      await twoFactor.reload();
    });
  };
  const footer = action.error ?? (users.failed ? t("settings.users.loadFailed") : t("settings.users.hint"));
  return (
    <div className={shared.page}>
      <ListGroup title={t("settings.users")} footer={footer}>
        {sortUsers(users.data ?? [], locale).map((user) => (
          <UserRow key={user.id} user={user} self={user.username === me?.username} busy={action.busy !== null}
            twoFactor={twoFactor.data?.userIds.includes(user.id) === true} onResetTwoFactor={() => setOpen({ kind: "twoFactor", user })}
            onApps={() => setOpen({ kind: "apps", user })} onFolders={() => setOpen({ kind: "folders", user })}
            onRole={() => setRole(user)} onReset={() => setOpen({ kind: "reset", user })} onRemove={() => setOpen({ kind: "remove", user })} />
        ))}
        <ListRow leading={<AppIcon icon={UserPlus} tone="blue" size={30} />} title={t("settings.users.add")} onClick={() => setOpen({ kind: "add" })} />
      </ListGroup>
      <MemberSpace />
      {users.data && !users.failed && <AccessGroups users={users.data} />}
      {open?.kind === "add" && <NewUserDialog onClose={close} onAdded={(user) => {
        close();
        users.set((list) => [...(list ?? []), user]);
      }} />}
      {open?.kind === "reset" && <ResetPasswordDialog user={open.user} onClose={close} />}
      {open?.kind === "apps" && <AppAccessDialog user={open.user} onClose={close} />}
      {open?.kind === "folders" && <SharedFoldersDialog user={open.user} onClose={close} />}
      {open?.kind === "twoFactor" && (
        <Dialog open onOpenChange={(o) => !o && close()} title={t("settings.users.twoFactor.reset.title", { name: shownName(open.user) })}
          description={t("settings.users.twoFactor.reset.hint")}
          actions={<>
            <Button onClick={close}>{t("common.cancel")}</Button>
            <Button variant="danger" onClick={() => resetTwoFactor(open.user)}>{t("settings.account.twoFactor.turnOff")}</Button>
          </>} />
      )}
      {open?.kind === "remove" && (
        <Dialog open onOpenChange={(o) => !o && close()} title={t("settings.users.remove.title", { name: shownName(open.user) })}
          description={t("settings.users.remove.hint")}
          actions={<>
            <Button onClick={close}>{t("common.cancel")}</Button>
            <Button variant="danger" onClick={() => remove(open.user)}>{t("settings.users.remove")}</Button>
          </>} />
      )}
    </div>
  );
}
