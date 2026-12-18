import { Eraser } from "@/design/icons";
import { useState } from "react";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { FactoryResetDialog } from "./FactoryResetDialog";

/**
 * Danger zone: erase LarOS's accounts, settings and apps and start over, keeping the user's files.
 * The confirmation, password and wait for the restart live in {@link FactoryResetDialog}.
 */
export function FactoryResetGroup() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <ListGroup anchor="settings.advanced.factoryReset" title={t("settings.advanced.factoryReset")} footer={t("settings.advanced.factoryReset.hint")}>
        <ListRow leading={<AppIcon icon={Eraser} tone="red" size={30} />}
          title={t("settings.advanced.factoryReset.row")}
          trailing={<Button size="sm" variant="danger" onClick={() => setOpen(true)}>{t("settings.advanced.factoryReset.start")}</Button>} />
      </ListGroup>
      {open && <FactoryResetDialog onClose={() => setOpen(false)} />}
    </>
  );
}
