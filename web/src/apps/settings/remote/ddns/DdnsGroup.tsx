import { Globe } from "@/design/icons";
import { useCallback, useState } from "react";
import { ddnsApi } from "@/api/ddns";
import type { DdnsDto } from "@/api/generated/DdnsDto";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { relativeTime } from "../../account/sessionText";
import { useAction } from "../../useAction";
import { useResource } from "../../useResource";
import { attempt } from "../attempt";
import styles from "../Remote.module.css";
import { DdnsDialog } from "./DdnsDialog";
import { ddnsBadge, failureKey } from "./ddnsView";

/** The row's second line: what failed, or the address the name points at and since when. */
function subtitle(ddns: DdnsDto | null): string {
  if (!ddns) return t("settings.remote.ddns.subtitle");
  const { ip, updatedAt, error } = ddns.status;
  if (ddns.enabled && error) return t(failureKey(error));
  if (!ip) return t("settings.remote.ddns.title");
  const when = updatedAt ? relativeTime(updatedAt, Date.now(), locale) : null;
  return when ? t("settings.remote.ddns.pointsSince", { ip, when }) : `→ ${ip}`;
}

/** Dynamic DNS: keeps a DuckDNS, Cloudflare or custom name pointing at this home's public address. */
export function DdnsGroup() {
  const setting = useResource(useCallback(() => ddnsApi.get(), []), 60_000);
  const action = useAction();
  const [editing, setEditing] = useState(false);
  const ddns = setting.data?.ddns ?? null;
  const badge = ddns ? ddnsBadge(ddns) : null;

  const update = () => void action.run("update", async () => setting.set({ ddns: await ddnsApi.update() }));
  const remove = () => void action.run("remove", async () => {
    await ddnsApi.remove();
    setting.set({ ddns: null });
  });

  return (
    <ListGroup anchor="settings.remote.ddns" title={t("settings.remote.ddns")}
      footer={<>{t("settings.remote.ddns.footer")}{action.error && <span className={styles.error} role="alert"> {action.error}</span>}</>}>
      <ListRow leading={<AppIcon icon={Globe} tone="teal" size={30} />}
        title={ddns?.fullName ?? t("settings.remote.ddns.title")}
        subtitle={subtitle(ddns)}
        trailing={
          <span className={styles.trailing}>
            {badge && <Badge tone={badge.tone} dot>{t(badge.label)}</Badge>}
            {ddns && <Button size="sm" variant="plain" disabled={action.busy !== null} onClick={remove}>{t("settings.remote.turnOff")}</Button>}
            {ddns?.enabled && <Button size="sm" variant="secondary" disabled={action.busy !== null} onClick={update}>{t("settings.remote.ddns.updateNow")}</Button>}
            <Button size="sm" variant={ddns ? "secondary" : "primary"} disabled={!setting.data} onClick={() => setEditing(true)}>
              {t(ddns ? "settings.remote.ddns.edit" : "settings.remote.turnOn")}
            </Button>
          </span>
        } />
      {editing && (
        <DdnsDialog current={ddns} onCancel={() => setEditing(false)} onSave={async (body) => {
          const error = await attempt(async () => setting.set({ ddns: await ddnsApi.save(body) }));
          if (!error) setEditing(false);
          return error;
        }} />
      )}
    </ListGroup>
  );
}
