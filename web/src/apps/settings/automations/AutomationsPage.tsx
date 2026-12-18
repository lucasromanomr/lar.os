import { Clock, Plus, Trash2, Zap } from "@/design/icons";
import { useCallback, useState } from "react";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { automationsApi } from "@/api/automations";
import type { AutomationDto } from "@/api/generated/AutomationDto";
import { AppIcon, Button, IconButton, ListGroup, ListRow, Toggle } from "@/design";
import { locale, t } from "@/i18n";
import { openFilesAt } from "../../files/openFilesAt";
import { relativeTime } from "../account/sessionText";
import shared from "../Settings.module.css";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { AddAutomationDialog } from "./AddAutomationDialog";
import { describeAutomation } from "./rules";
import styles from "./Automations.module.css";

/** How the last run went, in one line. */
function lastLine(a: AutomationDto, now: number): string {
  if (!a.last) return t("settings.automations.never");
  const when = relativeTime(a.last.at, now, locale) ?? t("notifications.now");
  const reason = a.action.archive ? t("settings.automations.archive.failed") : a.last.error;
  return a.last.error ? t("settings.automations.failed", { when, reason: reason ?? "" }) : t("settings.automations.ran", { when });
}

/** Automations: each with its rule in words, last run, Run now, on/off and delete; plus Add. */
export function AutomationsPage() {
  const list = useResource(useCallback(() => automationsApi.list(), []));
  const apps = useAppsOverview().data?.apps;
  const action = useAction();
  const [adding, setAdding] = useState(false);
  const [now, setNow] = useState(() => Date.now());
  const appName = (id: string) => apps?.find((a) => a.id === id)?.name ?? id;
  const replace = (saved: AutomationDto) => list.set((all) => (all ?? []).map((a) => (a.id === saved.id ? saved : a)));
  const toggle = (a: AutomationDto, enabled: boolean) =>
    void action.run(`toggle:${a.id}`, async () => replace(await automationsApi.update(a.id, { enabled })));
  const run = (a: AutomationDto) =>
    void action.run(`run:${a.id}`, async () => {
      const last = await automationsApi.run(a.id);
      setNow(Date.now());
      replace({ ...a, last });
    });
  const remove = (a: AutomationDto) =>
    void action.run(`remove:${a.id}`, async () => {
      await automationsApi.remove(a.id);
      list.set((all) => (all ?? []).filter((x) => x.id !== a.id));
    });

  const footer = action.error ?? t("settings.automations.hint");
  return (
    <div className={shared.page}>
      <ListGroup anchor="settings.automations.list" title={t("settings.automations.list")} footer={<span className={action.error ? styles.error : undefined}>{footer}</span>}>
        {list.data?.length === 0 && <li className={styles.empty}>{t("settings.automations.empty")}</li>}
        {list.data?.map((a) => (
          <ListRow key={a.id} leading={<AppIcon icon={a.trigger.kind === "daily" || a.trigger.kind === "every" ? Clock : Zap} tone="indigo" size={30} />}
            title={a.name} subtitle={<span className={styles.rule}><span>{describeAutomation(a, appName)}</span><span data-failed={Boolean(a.last?.error) || undefined}>{lastLine(a, now)}</span></span>}
            trailing={<>
              <span className={styles.commands}>
                <Button size="sm" disabled={action.busy !== null} onClick={() => run(a)}>
                  {action.busy === `run:${a.id}` ? t("common.loading") : t("settings.automations.run")}
                </Button>
                {a.action.archive && a.last && !a.last.error && (
                  <Button size="sm" variant="plain" onClick={() =>
                    openFilesAt(`Volumes/${a.action.archive?.volume}/LarOS Archive/${a.action.archive?.source}`)}>
                    {t("settings.automations.archive.review")}
                  </Button>
                )}
              </span>
              <IconButton size="sm" variant="ghost" label={t("settings.automations.delete", { name: a.name })} disabled={action.busy !== null}
                onClick={() => remove(a)}><Trash2 aria-hidden="true" /></IconButton>
              <Toggle label={t("settings.automations.enabled", { name: a.name })} checked={a.enabled} disabled={action.busy !== null}
                onChange={(on) => toggle(a, on)} />
            </>} />
        ))}
        <li className={styles.addRow}>
          <Button size="sm" icon={<Plus aria-hidden="true" />} onClick={() => setAdding(true)}>{t("settings.automations.add")}</Button>
        </li>
      </ListGroup>
      {adding && <AddAutomationDialog apps={apps ?? []} onClose={() => setAdding(false)} onAdded={(a) => list.set((all) => [...(all ?? []), a])} />}
    </div>
  );
}
