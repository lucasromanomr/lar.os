import { PencilLine } from "@/design/icons";
import { useState } from "react";
import { AppIcon, ListRow, TextField } from "@/design";
import { t } from "@/i18n";
import { patchServerSettings } from "@/shell/common/serverSettings";
import { errorMessageKey } from "../errorMessage";
import { checkServerName } from "./serverName";
import styles from "./General.module.css";

/** Editable server name, saved when the field loses focus or on Enter. */
export function ServerNameRow({ name }: { name: string | undefined }) {
  // `null` while not editing, so the field follows the server's value.
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const save = () => {
    if (draft === null) return;
    const check = checkServerName(draft);
    if (!check.ok) return setError(t(check.error));
    setError(null);
    setDraft(null);
    if (check.value !== name) patchServerSettings({ name: check.value }).catch((cause: unknown) => setError(t(errorMessageKey(cause))));
  };

  return (
    <ListRow
      leading={<AppIcon icon={PencilLine} tone="orange" size={30} />}
      title={t("settings.general.name")}
      subtitle={error ? <span className={styles.error}>{error}</span> : t("settings.general.name.hint")}
      trailing={
        <TextField label={t("settings.general.name")} hideLabel className={styles.nameField} value={draft ?? name ?? ""} disabled={name === undefined}
          maxLength={80} onChange={(e) => setDraft(e.target.value)} onBlur={save}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
      }
    />
  );
}
