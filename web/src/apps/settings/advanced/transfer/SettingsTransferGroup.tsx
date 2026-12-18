import { Download, Upload } from "@/design/icons";
import { useState } from "react";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { ExportSettingsDialog } from "./ExportSettingsDialog";
import { ImportSettingsDialog } from "./ImportSettingsDialog";

/** Settings transfer: save the settings as a password-protected file, or replace them with one. */
export function SettingsTransferGroup() {
  const [open, setOpen] = useState<"none" | "export" | "import">("none");
  const close = () => setOpen("none");
  return (
    <>
      <ListGroup anchor="settings.advanced.transfer" title={t("settings.advanced.transfer")} footer={t("settings.advanced.transfer.hint")}>
        <ListRow leading={<AppIcon icon={Download} tone="blue" size={30} />}
          title={t("settings.advanced.transfer.exportRow")}
          subtitle={t("settings.advanced.transfer.exportSubtitle")}
          trailing={<Button size="sm" onClick={() => setOpen("export")}>{t("settings.advanced.transfer.export")}</Button>} />
        <ListRow leading={<AppIcon icon={Upload} tone="orange" size={30} />}
          title={t("settings.advanced.transfer.importRow")}
          subtitle={t("settings.advanced.transfer.importSubtitle")}
          trailing={<Button size="sm" onClick={() => setOpen("import")}>{t("settings.advanced.transfer.import")}</Button>} />
      </ListGroup>
      {open === "export" && <ExportSettingsDialog onClose={close} />}
      {open === "import" && <ImportSettingsDialog onClose={close} />}
    </>
  );
}
