import { useState } from "react";
import type { InstallLibraryDto } from "@/api/generated/InstallLibraryDto";
import { Button, ListGroup, ListRow, Toggle } from "@/design";
import { Folder } from "@/design/icons";
import { t } from "@/i18n";
import { LibraryPicker } from "./LibraryPicker";
import styles from "./Install.module.css";

type Props = {
  service: string;
  selected?: InstallLibraryDto;
  onChange: (value?: InstallLibraryDto) => void;
};

/** Optional access to one library. Selecting another folder always resets to read only. */
export function LibraryField({ service, selected, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const grant = selected?.service === service ? selected : undefined;
  const writable = t("apps.store.library.write");
  return (
    <>
      <ListGroup footer={grant ? t("apps.store.library.location", { service }) : undefined}>
        <ListRow leading={<Folder aria-hidden="true" />} title={t("apps.store.library.label")}
          subtitle={grant ? <span className={styles.libraryPath}>{grant.folder}</span> : t("apps.store.library.optional")}
          onClick={() => setOpen(true)}
          trailing={grant && <Button variant="plain" size="sm" onClick={() => onChange()}>{t("common.clear")}</Button>} />
        {grant && (
          <ListRow title={writable} subtitle={grant.writable ? t("apps.store.library.warning") : t("apps.store.library.read")}
            trailing={<Toggle label={writable} checked={grant.writable} onChange={(value) => onChange({ ...grant, writable: value })} />} />
        )}
      </ListGroup>
      {open && (
        <LibraryPicker start={grant?.folder ?? ""} onCancel={() => setOpen(false)}
          onChoose={(folder) => { onChange({ service, folder, writable: false }); setOpen(false); }} />
      )}
    </>
  );
}
