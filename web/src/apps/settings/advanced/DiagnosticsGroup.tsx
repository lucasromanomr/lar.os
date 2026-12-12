import { FileText, RotateCcw } from "@/design/icons";
import { useState } from "react";
import { saveFile } from "@/apps/installed/logs/saveFile";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { collectReport } from "./collectReport";
import { buildReport, reportFileName } from "./diagnosticsReport";
import { RestartServiceDialog } from "./RestartServiceDialog";

/** Saves the support report built from the server's current state. */
async function downloadReport(): Promise<void> {
  const parts = await collectReport();
  const url = URL.createObjectURL(new Blob([buildReport(parts)], { type: "text/plain" }));
  saveFile(url, reportFileName(parts));
  setTimeout(() => URL.revokeObjectURL(url), 1_000);
}

/** A support report to download and a restart of the LarOS service, for when something is stuck. */
export function DiagnosticsGroup() {
  const [building, setBuilding] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const report = () => {
    setBuilding(true);
    void downloadReport().finally(() => setBuilding(false));
  };
  return (
    <>
      <ListGroup anchor="settings.advanced.diagnostics" title={t("settings.advanced.diagnostics")} footer={t("settings.advanced.diagnostics.hint")}>
        <ListRow leading={<AppIcon icon={FileText} tone="blue" size={30} />}
          title={t("settings.advanced.diagnostics.report")} subtitle={t("settings.advanced.diagnostics.reportHint")}
          trailing={<Button size="sm" disabled={building} onClick={report}>{t(building ? "settings.advanced.diagnostics.building" : "settings.advanced.diagnostics.download")}</Button>} />
        <ListRow leading={<AppIcon icon={RotateCcw} tone="orange" size={30} />}
          title={t("settings.advanced.diagnostics.restart")} subtitle={t("settings.advanced.diagnostics.restartHint")}
          trailing={<Button size="sm" onClick={() => setRestarting(true)}>{t("settings.advanced.diagnostics.restartButton")}</Button>} />
      </ListGroup>
      {restarting && <RestartServiceDialog onClose={() => setRestarting(false)} />}
    </>
  );
}
