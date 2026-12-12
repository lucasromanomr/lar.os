import { accessGroups } from "@/api/accessGroups";
import { useCallback, useState } from "react";
import { appAccessApi } from "@/api/appAccess";
import { JobIcon } from "@/lib/appJobs/PresenceIcon";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import type { UserDto } from "@/api/generated/UserDto";
import { AppIcon, Button, Dialog, ListGroup, ListRow, Toggle } from "@/design";
import { Boxes } from "@/design/icons";
import { t } from "@/i18n";
import { shownName } from "../account/profileText";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import styles from "../account/Account.module.css";

/** Picks the installed apps a member may see on the desktop and open; the rest stay hidden. */
export function AppAccessDialog({ user, onClose }: { user: UserDto; onClose: () => void }) {
  const apps = useAppsOverview();
  const groups = useResource(accessGroups.list);
  const inherited = (app: string) => {
    if (groups.failed) return t("groups.unknown");
    const names = groups.data?.filter((g) => g.members.includes(user.id) && g.apps.includes(app)).map((g) => g.name);
    return names?.length ? t("groups.inherited", { names: names.join(", ") }) : undefined;
  };
  const { jobs } = useAppEvents();
  const granted = useResource(useCallback(() => appAccessApi.get(user.id), [user.id]));
  const [chosen, setChosen] = useState<ReadonlySet<string> | null>(null);
  const action = useAction();
  // The person's changes, over what the server had granted.
  const shown = chosen ?? (granted.data ? new Set(granted.data.apps) : null);
  const toggle = (id: string, on: boolean) => {
    const next = new Set(shown);
    if (on) next.add(id);
    else next.delete(id);
    setChosen(next);
  };
  const save = () => void action.run("save", () => appAccessApi.set(user.id, [...(shown ?? [])])).then((ok) => ok && onClose());
  const failed = apps.failed || granted.failed;
  const list = apps.data?.apps ?? [];
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.users.apps.title", { name: shownName(user) })}
      description={t("settings.users.apps.hint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={action.busy !== null || shown === null} onClick={save}>{t("common.save")}</Button>
      </>}>
      <ListGroup footer={failed ? t("settings.users.apps.loadFailed") : list.length === 0 && apps.data ? t("settings.users.apps.none") : undefined}>
        {shown && list.map((app) => (
          <ListRow key={app.id} leading={<JobIcon job={jobs.get(app.id)}><AppIcon icon={Boxes} tone="indigo" size={30} src={app.icon} /></JobIcon>} title={app.name} subtitle={inherited(app.id)}
            trailing={<Toggle label={app.name} checked={shown.has(app.id)} onChange={(on) => toggle(app.id, on)} />} />
        ))}
      </ListGroup>
      {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
    </Dialog>
  );
}
