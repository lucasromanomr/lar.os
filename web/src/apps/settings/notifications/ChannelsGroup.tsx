import { Globe, Mail, Plus, Send, Trash2 } from "@/design/icons";
import { useCallback, useState } from "react";
import type { ChannelDto } from "@/api/generated/ChannelDto";
import { notificationsApi } from "@/api/notifications";
import { AppIcon, Button, IconButton, ListGroup, ListRow, Toggle, type Tone } from "@/design";
import type { IconComponent } from "@/design/icons";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { AddChannelDialog } from "./AddChannelDialog";
import styles from "./Notifications.module.css";

const KIND_LOOK: Record<string, { icon: IconComponent; tone: Tone }> = {
  telegram: { icon: Send, tone: "blue" },
  email: { icon: Mail, tone: "orange" },
  webhook: { icon: Globe, tone: "purple" },
};

/** Saved channels with on/off, Test and Delete, and a button to add one. */
export function ChannelsGroup() {
  const load = useCallback(() => notificationsApi.channels(), []);
  const channels = useResource(load);
  const action = useAction();
  const [adding, setAdding] = useState(false);
  const [tested, setTested] = useState<string | null>(null);

  const replace = (saved: ChannelDto) => channels.set((list) => (list ?? []).map((c) => (c.id === saved.id ? saved : c)));
  const toggle = (c: ChannelDto, enabled: boolean) =>
    void action.run(`toggle:${c.id}`, async () => replace(await notificationsApi.updateChannel(c.id, { enabled })));
  const test = (c: ChannelDto) => {
    setTested(null);
    void action.run(`test:${c.id}`, async () => {
      await notificationsApi.testChannel(c.id);
      setTested(c.name);
    });
  };
  const remove = (c: ChannelDto) =>
    void action.run(`remove:${c.id}`, async () => {
      await notificationsApi.removeChannel(c.id);
      channels.set((list) => (list ?? []).filter((x) => x.id !== c.id));
    });

  const footer = action.error ?? (tested ? t("settings.notifications.testSent", { name: tested }) : t("settings.notifications.channelsHint"));
  return (
    <ListGroup anchor="settings.notifications.channels" title={t("settings.notifications.channels")} footer={<span className={action.error ? styles.error : undefined}>{footer}</span>}>
      {channels.data?.map((c) => {
        const look = KIND_LOOK[c.kind] ?? { icon: Globe, tone: "graphite" as Tone };
        return (
          <ListRow key={c.id} leading={<AppIcon icon={look.icon} tone={look.tone} size={30} />} title={c.name}
            subtitle={`${c.summary} · ${t(`settings.notifications.level.${c.minLevel as "info"}`)}`}
            trailing={<>
              <Button size="sm" disabled={action.busy !== null} onClick={() => test(c)}>{t("settings.notifications.test")}</Button>
              <IconButton size="sm" variant="ghost" label={t("settings.notifications.delete", { name: c.name })} disabled={action.busy !== null}
                onClick={() => remove(c)}><Trash2 aria-hidden="true" /></IconButton>
              <Toggle label={t("settings.notifications.enabled", { name: c.name })} checked={c.enabled} disabled={action.busy !== null}
                onChange={(on) => toggle(c, on)} />
            </>} />
        );
      })}
      <li className={styles.addRow}>
        <Button size="sm" icon={<Plus aria-hidden="true" />} onClick={() => setAdding(true)}>{t("settings.notifications.add")}</Button>
      </li>
      {adding && <AddChannelDialog onClose={() => setAdding(false)} onAdded={(c) => channels.set((list) => [...(list ?? []), c])} />}
    </ListGroup>
  );
}
