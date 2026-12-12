import { type ReactNode, useState } from "react";
import type { AppDto } from "@/api/apps";
import { jobsApi, type AppSettingsDto } from "@/api/appJobs";
import { Button, Sheet, SheetPage, Spinner } from "@/design";
import { t } from "@/i18n";
import { useReloadAfterJob } from "./useReloadAfterJob";
import { useAsync } from "@/lib/useAsync";
import { AppNotes } from "@/apps/store/install/AppNotes";
import { ComposeEditor } from "./advanced/ComposeEditor";
import { GeneralSection } from "./advanced/GeneralSection";
import { MoveData } from "./advanced/MoveData";
import { OverridesSection } from "./advanced/OverridesSection";
import { RepairPermissions } from "./advanced/RepairPermissions";
import { PAGE_ICONS } from "./pageIcons";
import { pageTitle, SETTINGS_PAGES, type SettingsPage } from "./pages";
import { WebAccess } from "./WebAccess";
import { ServiceSummary } from "./ServiceSummary";
import { ProtectionPage } from "./ProtectionPage";
import { Dependencies } from "./dependencies/Dependencies";
import { ImageTagsSection } from "./ImageTagsSection";
import { SettingsForm } from "./SettingsForm";
import styles from "./AppSettings.module.css";

type Props = {
  app: AppDto;
  /** The page on screen, or `null` while the sheet is closed. */
  page: SettingsPage | null;
  onPage: (page: SettingsPage | null) => void;
  /** A job runs for the app: nothing that starts another may be saved. */
  busy: boolean;
  /** Changes when a job of the app moves, to reload what the job changed. */
  refresh: string;
};

/**
 * Every setting of one app in a large sheet, one page per part (name, icon and folder permissions, runtime, image tags, ports,
 * variables, folders, labels, compose file). Pages stay mounted while the sheet is open, so a
 * draft on one survives a look at another; each page saves on its own.
 */
export function SettingsSheet({ app, page, onPage, busy, refresh }: Props) {
  const open = page !== null;
  // The page shown while the sheet plays its closing animation, and a fresh load on every opening.
  const [last, setLast] = useState<SettingsPage>(page ?? "general");
  const [opens, setOpens] = useState(open ? 1 : 0);
  const [wasOpen, setWasOpen] = useState(open);
  if (page !== null && page !== last) setLast(page);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) setOpens(opens + 1);
  }
  const current = page ?? last;

  return (
    <Sheet
      open={open}
      onOpenChange={(next) => !next && onPage(null)}
      title={t("installed.settings.sheetTitle", { name: app.name })}
      closeLabel={t("common.close")}
      size="lg"
      nav={{
        label: t("installed.settings.title"),
        items: SETTINGS_PAGES.map((value) => ({ value, label: t(pageTitle(value)), icon: PAGE_ICONS[value] })),
        value: current,
        onChange: onPage,
      }}
    >
      <Pages key={opens} app={app} page={current} busy={busy} refresh={refresh} onClose={() => onPage(null)} onRuntime={() => onPage("runtime")} />
    </Sheet>
  );
}

type PagesProps = { app: AppDto; page: SettingsPage; busy: boolean; refresh: string; onClose: () => void; onRuntime: () => void };

function Pages({ app, page, busy, refresh, onRuntime, onClose }: PagesProps) {
  const appId = app.id;
  const loaded = useAsync(`settings:${appId}`, () => jobsApi.settings(appId));
  const gpu = useAsync("gpu", () => jobsApi.gpu());
  const [saved, setSaved] = useState<{ source: AppSettingsDto; value: AppSettingsDto } | null>(null);
  const [notes, setNotes] = useState(false);

  useReloadAfterJob(refresh, busy, loaded.reload);

  const source = loaded.data;
  if (!source) return loaded.failed ? (
    <p className={styles.error} role="alert">{t("common.loadFailed")}</p>
  ) : <Spinner label={t("common.loading")} className={styles.spinner} />;
  const settings = saved?.source === source ? saved.value : source;
  const setSettings = (value: AppSettingsDto) => setSaved({ source, value });

  return (
    <>
      <VisitedPage active={page === "general"}>
        <WebAccess app={app} settings={settings} />
        <ServiceSummary settings={settings} onEdit={onRuntime} />
        {settings.notes && (
          <div>
            <Button size="sm" aria-expanded={notes} onClick={() => setNotes(!notes)}>
              {t(notes ? "installed.defaults.hideNotes" : "apps.notes.title")}
            </Button>
            {notes && <AppNotes notes={settings.notes} />}
          </div>
        )}
        <GeneralSection appId={appId} settings={settings} onSaved={setSettings} />
        <RepairPermissions appId={appId} busy={busy} />
      </VisitedPage>
      <VisitedPage active={page === "runtime"}>
        <ServiceSummary settings={settings} />
        <SettingsForm appId={appId} initial={settings} gpu={gpu.data ?? null} busy={busy} onSaved={setSettings} />
      </VisitedPage>
      <VisitedPage active={page === "protection"}>
        <ProtectionPage appId={appId} busy={busy} refresh={refresh} onClose={onClose} />
      </VisitedPage>
      <VisitedPage active={page === "dependencies"}>
        <Dependencies appId={appId} busy={busy} />
      </VisitedPage>
      <VisitedPage active={page === "imageTags"}>
        <ImageTagsSection appId={appId} settings={settings} busy={busy} onSaved={setSettings} onRuntime={onRuntime} />
      </VisitedPage>
      {(["ports", "env", "volumes", "labels"] as const).map((kind) => (
        <VisitedPage key={kind} active={page === kind}>
          {kind === "volumes" && <MoveData appId={appId} running={app.status === "running"} busy={busy} refresh={refresh} />}
          <OverridesSection appId={appId} kind={kind} settings={settings} busy={busy} onSaved={setSettings} />
        </VisitedPage>
      ))}
      <VisitedPage active={page === "compose"}>
        <ComposeEditor appId={appId} busy={busy} refresh={refresh} />
      </VisitedPage>
    </>
  );
}

// Defer the YAML request and sensitive editor fields until the user opens that page.
function VisitedPage({ active, children }: { active: boolean; children: ReactNode }) {
  const [visited, setVisited] = useState(active);
  if (active && !visited) setVisited(true);
  return visited ? <SheetPage active={active}>{children}</SheetPage> : null;
}
