import { useContext, useState } from "react";
import { currentUsername } from "@/auth/currentUser";
import { Button, LinkButton, ListGroup, ListRow, ProgressBar, QrCode, Sheet, Toggle } from "@/design";
import { t } from "@/i18n";
import { storeApi } from "@/api/apps";
import { useAsync } from "@/lib/useAsync";
import { unavailablePublicApp } from "@/lib/PublicAppNotice";
import { appPage, openAppPage } from "@/lib/appMenu";
import { SourcesContext, useInstalled } from "../installed";
import { sourceName } from "../selection";
import { pairingOrigin, type Guide } from "./guides";
import { AlbumSearch } from "./AlbumSearch";
import styles from "./DeviceGuide.module.css";

type Props = { project: string; guide: Guide; onOpenApp: (id: string) => void };

function readMarks(key: string) {
  try {
    const stored = Number(localStorage.getItem(key));
    return Number.isSafeInteger(stored) && stored > 0 && stored < 16 ? stored : 0;
  } catch {
    return 0;
  }
}

function Checklist({ id }: { id: Guide["id"] }) {
  const key = "lar.devices.v1:" + id + ":" + (currentUsername() ?? "");
  const [marks, setMarks] = useState(() => readMarks(key));
  const steps = t(`devices.${id}.steps`).split("\n");
  const done = steps.filter((_, i) => marks & (1 << i)).length;
  const progress = t("devices.progress", { done, total: steps.length });
  function mark(index: number) {
    const next = marks ^ (1 << index);
    setMarks(next);
    try {
      localStorage.setItem(key, String(next));
    } catch {
      // Storage may be disabled. The open checklist remains usable.
    }
  }
  return (
    <>
      <ProgressBar label={progress} kind="accent" percent={done / steps.length * 100} />
      <ListGroup title={progress} footer={t("devices.manual")}>
        {steps.map((step, index) => (
          <ListRow key={step} title={<span className={styles.step}>{step}</span>} trailing={<Toggle checked={Boolean(marks & (1 << index))}
            onChange={() => mark(index)} label={step} />} />
        ))}
      </ListGroup>
    </>
  );
}

function Match({ id, name, source, showAddress, open }: {
  id: string; name: string; source: string; showAddress: boolean; open: () => void;
}) {
  const installed = useInstalled(id);
  const origin = installed && showAddress && !installed.publicAccess ? pairingOrigin(appPage(installed)) : null;
  return (
    <>
      <ListRow title={name} subtitle={source} onClick={open} />
      {installed?.publicAccess && showAddress && (installed.publicHost || unavailablePublicApp(installed)) &&
        <ListRow title={t("apps.store.open")} trailing={<Button size="sm" onClick={() => openAppPage(installed)}>{t("apps.store.open")}</Button>} />}
      {installed && origin && <ListRow title={
        <span className={styles.address}>
          <QrCode value={origin} label={t("devices.address")} />
          {origin}
          <Button size="sm" onClick={() => openAppPage(installed)}>{t("apps.store.open")}</Button>
        </span>
      } subtitle={t("devices.lan")} />}
    </>
  );
}

/** Keep external documentation, local catalog matches and user-confirmed progress distinct. */
export function DeviceGuide({ project, guide, onOpenApp }: Props) {
  const [show, setShow] = useState(false);
  return (
    <>
      <Button size="sm" className={styles.launch} onClick={() => setShow(true)}>{t(`devices.${guide.id}.title`)}</Button>
      {show && <Walkthrough project={project} guide={guide} onOpenApp={onOpenApp} close={() => setShow(false)} />}
    </>
  );
}

function Walkthrough({ project, guide, close, onOpenApp }: Props & { close: () => void }) {
  const sources = useContext(SourcesContext);
  const matches = useAsync(project, () => storeApi.apps({ q: project }));
  const results = matches.data?.filter((entry) => entry.name.toLowerCase() === project.toLowerCase() && entry.runsHere);
  return (
    <Sheet open onOpenChange={(open) => { if (!open) close(); }} title={t(`devices.${guide.id}.title`)}
      description={t(`devices.${guide.id}.note`)} closeLabel={t("common.close")}>
      <div className={styles.guide}>
        {matches.failed ? <Button onClick={matches.reload}>{t("common.retry")}</Button>
          : matches.loading ? <p role="status">{t("common.loading")}</p>
          : results?.length ? <ListGroup title={t("devices.available")} footer={t("devices.verify")}>
              {results.map((app) => {
                const source = sources.get(app.storeId);
                return <Match key={app.id} id={app.id} name={app.name} showAddress={guide.id === "phone"}
                  source={[source ? sourceName(source) : app.storeId, app.developer].filter(Boolean).join(" · ")}
                  open={() => { close(); onOpenApp(app.id); }} />;
              })}
            </ListGroup> : <p>{t("devices.unavailable", { project })}</p>}
        <Checklist id={guide.id} />
        {guide.id === "albums" && <AlbumSearch />}
        <div className={styles.links}>
          <LinkButton href={guide.client} target="_blank" rel="noopener noreferrer">{t(guide.id === "albums" ? "devices.filters" : "devices.client")}</LinkButton>
          <LinkButton href={guide.docs} target="_blank" rel="noopener noreferrer">{t("devices.help")}</LinkButton>
        </div>
      </div>
    </Sheet>
  );
}
