import { useState } from "react";
import { accessGroups } from "@/api/accessGroups";
import type { AccessGroupDto } from "@/api/generated/AccessGroupDto";
import type { UserDto } from "@/api/generated/UserDto";
import { Button, Dialog, ListGroup, ListRow, Sheet, SheetFooter, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { shownName } from "../account/profileText";
import { useResource } from "../useResource";
import { useAction } from "../useAction";
import shared from "../Settings.module.css";

const empty: AccessGroupDto = { name: "", apps: [], members: [], id: null, revision: 0 };

function toggle<T>(list: T[], value: T) {
  return list.includes(value) ? list.filter((entry) => entry !== value) : [...list, value];
}

/** Create reusable app grants without overwriting a person's individual choices. */
export function AccessGroups({ users }: { users: UserDto[] }) {
  const groups = useResource(accessGroups.list);
  const [editing, edit] = useState<AccessGroupDto>();
  const [status, setStatus] = useState("");
  const open = (item: AccessGroupDto) => {
    setStatus("");
    edit(item);
  };
  const changed = (message: string) => {
    setStatus(message);
    edit(undefined);
    void groups.reload();
  };
  return (
    <>
      <ListGroup anchor="groups.title" title={t("groups.title")} footer={t("groups.notice")}>
        {groups.data?.map((group) => (
          <ListRow key={group.id} title={group.name} onClick={() => open(group)}
            subtitle={t("groups.count", { people: group.members.length, apps: group.apps.length })} />
        ))}
        {groups.failed
          ? <ListRow title={t("common.loadFailed")} onClick={() => void groups.reload()} subtitle={t("common.retry")} />
          : groups.data && <ListRow title={t("groups.new")} onClick={() => open(empty)} />}
      </ListGroup>
      {status && <p role="status">{status}</p>}
      {editing && <GroupEditor initial={editing} users={users.filter((user) => user.role === "member")}
        changed={changed} cancel={() => { edit(undefined); void groups.reload(); }} />}
    </>
  );
}

type EditorProps = { initial: AccessGroupDto; users: UserDto[]; changed: (message: string) => void; cancel: () => void };

function GroupEditor({ initial, users, changed, cancel }: EditorProps) {
  const apps = useAppsOverview();
  const action = useAction();
  const [group, set] = useState(initial);
  const [removing, confirm] = useState(false);
  const busy = action.busy !== null;
  const save = async () => {
    const members = group.members.filter((id) => users.some((user) => user.id === id));
    if (await action.run("save", () => accessGroups.save({ ...group, members }))) changed(t("groups.saved"));
  };
  const remove = async () => {
    confirm(false);
    if (await action.run("remove", () => accessGroups.remove(initial))) changed(t("groups.removed"));
  };
  return (
    <Sheet open title={initial.name || t("groups.new")} description={t("groups.help")} closeLabel={t("common.close")}
      onOpenChange={(open) => { if (!open && !busy) cancel(); }}>
      <div className={shared.page}>
        <TextField label={t("groups.name")} value={group.name} maxLength={60} disabled={busy}
          onChange={(e) => set({ ...group, name: e.target.value })} />
        <ListGroup title={t("groups.members")} footer={!users.length ? t("groups.noMembers") : undefined}>
          {users.map((user) => <ListRow key={user.id} title={shownName(user)} subtitle={user.username}
            trailing={<Toggle checked={group.members.includes(user.id)} label={user.username} disabled={busy}
              onChange={() => set({ ...group, members: toggle(group.members, user.id) })} />} />)}
        </ListGroup>
        <ListGroup title={t("settings.users.apps.title", { name: group.name || t("groups.title") })}
          footer={apps.failed ? t("settings.users.apps.loadFailed") : !apps.data?.apps.length ? t("settings.users.apps.none") : undefined}>
          {apps.data?.apps.map((app) => <ListRow key={app.id} title={app.name} subtitle={app.id}
            trailing={<Toggle checked={group.apps.includes(app.id)} label={app.name} disabled={busy}
              onChange={() => set({ ...group, apps: toggle(group.apps, app.id) })} />} />)}
        </ListGroup>
        {initial.id !== null && <Button variant="danger" disabled={busy} onClick={() => confirm(true)}>{t("groups.remove")}</Button>}
      </div>
      <SheetFooter cancel={t("common.cancel")} start={action.error && <span role="alert">{action.error}</span>}>
        <Button variant="primary" onClick={() => void save()} disabled={busy || apps.failed || !apps.data || !group.name.trim()}>
          {t("common.save")}
        </Button>
      </SheetFooter>
      {removing && <Dialog open onOpenChange={confirm} title={t("groups.remove")} description={t("groups.confirm", { name: initial.name })}
        actions={<>
          <Button onClick={() => confirm(false)}>{t("common.cancel")}</Button>
          <Button variant="danger" onClick={() => void remove()}>{t("groups.remove")}</Button>
        </>} />}
    </Sheet>
  );
}
