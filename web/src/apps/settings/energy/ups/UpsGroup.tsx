import { Power } from "@/design/icons";
import { useCallback } from "react";
import type { UpsDto } from "@/api/generated/UpsDto";
import { upsApi } from "@/api/ups";
import { AppIcon, Badge, Button, ListGroup, ListRow, Select, Toggle } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../../useAction";
import { useResource } from "../../useResource";
import styles from "../Energy.module.css";
import { THRESHOLDS, upsBadge, upsSubtitle } from "./upsView";

/** The rows below the UPS: power off on battery, and at what charge. */
function ShutdownRows({ data, save }: { data: UpsDto; save: (shutdown: boolean, shutdownAt: number) => void }) {
  const { shutdown, shutdownAt } = data.settings;
  const options = THRESHOLDS.map((value) => ({ value, label: `${value}%` }));
  return (
    <>
      <ListRow title={t("settings.energy.ups.shutdown")} subtitle={t("settings.energy.ups.shutdownHint")}
        trailing={<Toggle label={t("settings.energy.ups.shutdown")} checked={shutdown} onChange={(v) => save(v, shutdownAt)} />} />
      {shutdown && (
        <ListRow title={t("settings.energy.ups.shutdownAt")}
          trailing={<Select label={t("settings.energy.ups.shutdownAt")} hideLabel className={styles.dayField} options={options}
            value={String(shutdownAt) as (typeof THRESHOLDS)[number]} onChange={(v) => save(true, Number(v))} />} />
      )}
    </>
  );
}

/** UPS (no-break): its battery through NUT, the setup when NUT is missing, and the shutdown rule. */
export function UpsGroup() {
  const ups = useResource(useCallback(() => upsApi.get(), []), 10_000);
  const action = useAction();
  const data = ups.data;
  const device = data?.ups ?? null;
  const badge = device ? upsBadge(device) : null;
  const settingUp = action.busy === "setup";

  const setUp = () => void action.run("setup", async () => ups.set(await upsApi.setUp()));
  const save = (shutdown: boolean, shutdownAt: number) => void action.run("save", async () => {
    const settings = await upsApi.saveSettings({ shutdown, shutdownAt });
    ups.set((current) => (current ? { ...current, settings } : current));
  });

  const subtitle = settingUp ? t("settings.energy.ups.settingUp")
    : device ? upsSubtitle(device)
    : data?.nut === "noUps" ? t("settings.energy.ups.noUps") : t("settings.energy.ups.missing");

  return (
    <ListGroup anchor="settings.energy.ups" title={t("settings.energy.ups")}
      footer={<span className={action.error ? styles.error : undefined}>{action.error ?? t("settings.energy.ups.hint")}</span>}>
      <ListRow leading={<AppIcon icon={Power} tone="yellow" size={30} />}
        title={device?.model ?? device?.name ?? t("settings.energy.ups.title")}
        subtitle={subtitle}
        trailing={badge ? <Badge tone={badge.tone} dot>{t(badge.label)}</Badge>
          : <Button size="sm" variant="primary" disabled={!data || action.busy !== null} onClick={setUp}>
            {t(data?.nut === "noUps" ? "settings.energy.ups.searchAgain" : "settings.energy.ups.setUp")}
          </Button>} />
      {data && device && <ShutdownRows data={data} save={save} />}
    </ListGroup>
  );
}
