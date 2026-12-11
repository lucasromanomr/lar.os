import { useState } from "react";
import { accountApi } from "@/api/account";
import type { ProfileDto } from "@/api/generated/ProfileDto";
import { AppIcon, ListRow, TextField } from "@/design";
import { UserCircle } from "@/design/icons";
import { t } from "@/i18n";
import type { Action } from "../useAction";
import { publishProfile } from "./profileStore";
import styles from "./Account.module.css";

/** Display name, saved when the field loses focus or on Enter; blank goes back to the login name. */
export function NameRow({ profile, action }: { profile: ProfileDto; action: Action }) {
  // `null` while not editing, so the field follows the stored name.
  const [draft, setDraft] = useState<string | null>(null);
  const label = t("settings.account.name");
  const save = () => {
    if (draft === null) return;
    setDraft(null);
    if (draft.trim() === (profile.displayName ?? "")) return;
    void action.run("name", async () => publishProfile(await accountApi.setDisplayName(draft)));
  };
  return (
    <ListRow leading={<AppIcon icon={UserCircle} tone="blue" size={30} />} title={label}
      subtitle={t("settings.account.name.hint")}
      trailing={<TextField label={label} hideLabel className={styles.nameField} value={draft ?? profile.displayName ?? ""}
        placeholder={profile.username} maxLength={64} autoComplete="name"
        onChange={(e) => setDraft(e.target.value)} onBlur={save}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />} />
  );
}
