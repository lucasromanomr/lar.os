import { useState } from "react";
import { jobsApi } from "@/api/appJobs";
import { disksApi } from "@/api/disks";
import { Button, Section, Select, Spinner } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { useAsync } from "@/lib/useAsync";
import { SaveFeedback } from "../SaveFeedback";
import { useReloadAfterJob } from "../useReloadAfterJob";
import { useSaveSettings } from "./useSaveSettings";
import styles from "./Advanced.module.css";

type Props = { appId: string; busy: boolean; running: boolean; refresh: string };

export function MoveData({ appId, busy, running, refresh }: Props) {
  const [open, setOpen] = useState(false);
  const location = useAsync(appId, () => jobsApi.dataLocation(appId));
  useReloadAfterJob(refresh, busy, location.reload);
  const save = useSaveSettings(appId);
  const locked = busy || save.sending;
  return (
    <Section inset={false} title={t("installed.moveData.title")}>
      {location.loading ? <Spinner label={t("common.loading")} /> : location.failed ? (
        <>
          <span className={styles.error} role="alert">{t("errors.appDiskMissing")}</span>
          <div><Button onClick={location.reload}>{t("common.retry")}</Button></div>
        </>
      ) : location.data ? (
        <>
          <span className={styles.hint}>{t("installed.moveData.moved")}</span>
          <span className={styles.entry}>{location.data}</span>
          <span className={styles.hint}>{t("installed.moveData.keep")}</span>
        </>
      ) : (
        <>
          <span className={styles.hint}>{t("installed.moveData.hint", { id: appId })}</span>
          {!running && !busy && <span className={styles.hint}>{t("errors.appMoveNeedsRunning")}</span>}
          {open ? (
            <Destinations
              locked={locked || !running}
              onCancel={() => setOpen(false)}
              onMove={(id) => void save.moveData(id).then((ticket) => { if (ticket) setOpen(false); })}
            />
          ) : (
            <div><Button disabled={locked || !running} onClick={() => setOpen(true)}>{t("installed.moveData.button")}</Button></div>
          )}
        </>
      )}
      <SaveFeedback state={save.state} changed={false} />
    </Section>
  );
}

function Destinations({ locked, onCancel, onMove }: {
  locked: boolean; onCancel: () => void; onMove: (uuid: string) => void;
}) {
  const [selected, setSelected] = useState("");
  const disks = useAsync("disks", disksApi.list);
  const options = (disks.data?.disks ?? []).filter((disk) => !disk.system).flatMap((disk) =>
    disk.partitions.flatMap((p) => {
      if (!p.uuid || p.fsType !== "ext4" || !p.mountPoint?.match(/\/Volumes\/[^/]+$/)) return [];
      const name = p.mountPoint.split("/").at(-1) ?? p.name;
      const label = p.totalBytes === null || p.usedBytes === null ? name : t("installed.moveData.free", {
        name, size: formatBytes(Math.max(0, p.totalBytes - p.usedBytes), locale),
      });
      return [{ value: p.uuid, label }];
    }));
  const target = options.find((item) => item.value === selected);
  return (
    <>
      {disks.loading ? <Spinner label={t("common.loading")} /> : disks.failed || !options.length ? (
        <>
          <span className={styles.hint}>{t(disks.failed ? "common.loadFailed" : "installed.moveData.empty")}</span>
          <div><Button onClick={disks.reload}>{t("common.retry")}</Button></div>
        </>
      ) : (
        <Select
          label={t("installed.moveData.target")}
          options={[{ value: "", label: t("installed.moveData.choose") }, ...options]}
          value={target?.value ?? ""}
          onChange={setSelected}
          disabled={locked}
        />
      )}
      {target && <span className={styles.hint}>{t("installed.moveData.warning")}</span>}
      <div className={styles.pair}>
        <Button onClick={onCancel}>{t("common.cancel")}</Button>
        {target && (
          <Button variant="primary" disabled={locked || disks.loading || disks.failed} onClick={() => onMove(target.value)}>
            {t("installed.moveData.confirm")}
          </Button>
        )}
      </div>
    </>
  );
}
