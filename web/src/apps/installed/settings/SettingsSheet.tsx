import { useState } from "react";
import { jobsApi, type AppSettingsDto, type GpuDto } from "@/api/appJobs";
import { Sheet, SheetPage, Spinner } from "@/design";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { AppNotes } from "@/apps/store/install/AppNotes";
import { ComposeEditor } from "./advanced/ComposeEditor";
import { GeneralSection } from "./advanced/GeneralSection";
import { OverridesSection } from "./advanced/OverridesSection";
import { RepairPermissions } from "./advanced/RepairPermissions";
import { PAGE_ICONS } from "./pageIcons";
import { pageTitle, SETTINGS_PAGES, type SettingsPage } from "./pages";
import { SettingsForm } from "./SettingsForm";
import styles from "./AppSettings.module.css";

type Props = {
  appId: string;
  appName: string;
  /** The page on screen, or `null` while the sheet is closed. */
  page: SettingsPage | null;
  onPage: (page: SettingsPage | null) => void;
  /** A job runs for the app: nothing that starts another may be saved. */
  busy: boolean;
  /** Changes when a job of the app moves, to reload what the job changed. */
  refresh: string;
};

/**
 * Every setting of one app in a large sheet, one page per part (name, icon and folder permissions, runtime, ports,
 * variables, folders, labels, compose file). Pages stay mounted while the sheet is open, so a
 * draft on one survives a look at another; each page saves on its own.
 */
export function SettingsSheet({ appId, appName, page, onPage, busy, refresh }: Props) {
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
  const loaded = useAsync(`settings:${appId}:${opens}`, () => jobsApi.settings(appId));
  const gpu = useAsync("gpu", () => jobsApi.gpu());
  const current = page ?? last;

  return (
    <Sheet
      open={open}
      onOpenChange={(next) => !next && onPage(null)}
      title={t("installed.settings.sheetTitle", { name: appName })}
      closeLabel={t("common.close")}
      size="lg"
      nav={{
        label: t("installed.settings.title"),
        items: SETTINGS_PAGES.map((value) => ({ value, label: t(pageTitle(value)), icon: PAGE_ICONS[value] })),
        value: current,
        onChange: onPage,
      }}
    >
      {loaded.data ? (
        <Pages key={opens} appId={appId} initial={loaded.data} gpu={gpu.data ?? null} page={current} busy={busy} refresh={refresh} />
      ) : loaded.failed ? (
        <p className={styles.error}>{t("common.loadFailed")}</p>
      ) : (
        <Spinner label={t("common.loading")} className={styles.spinner} />
      )}
    </Sheet>
  );
}

type PagesProps = { appId: string; initial: AppSettingsDto; gpu: GpuDto | null; page: SettingsPage; busy: boolean; refresh: string };

function Pages({ appId, initial, gpu, page, busy, refresh }: PagesProps) {
  // Shared by every page: a save on one shows on the others.
  const [settings, setSettings] = useState(initial);
  return (
    <>
      <SheetPage active={page === "general"}>
        {settings.notes && <AppNotes notes={settings.notes} />}
        <GeneralSection appId={appId} settings={settings} onSaved={setSettings} />
        <RepairPermissions appId={appId} busy={busy} />
      </SheetPage>
      <SheetPage active={page === "runtime"}>
        <SettingsForm appId={appId} initial={settings} gpu={gpu} busy={busy} onSaved={setSettings} />
      </SheetPage>
      {(["ports", "env", "volumes", "labels"] as const).map((kind) => (
        <SheetPage key={kind} active={page === kind}>
          <OverridesSection appId={appId} kind={kind} settings={settings} busy={busy} onSaved={setSettings} />
        </SheetPage>
      ))}
      <SheetPage active={page === "compose"}>
        <ComposeEditor appId={appId} busy={busy} refresh={refresh} />
      </SheetPage>
    </>
  );
}
