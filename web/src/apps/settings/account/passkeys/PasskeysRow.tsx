import { useCallback, useState } from "react";
import { passkeysApi } from "@/api/passkeys";
import { AppIcon, Badge, ListRow } from "@/design";
import { Fingerprint } from "@/design/icons";
import { t } from "@/i18n";
import { useResource } from "../../useResource";
import { PasskeysDialog } from "./PasskeysDialog";

/** The passkeys row of Sign-in and security: how many, and the dialog to manage them. */
export function PasskeysRow() {
  const list = useResource(useCallback(() => passkeysApi.list(), []));
  const [open, setOpen] = useState(false);
  const count = list.data?.length ?? 0;
  return (
    <>
      <ListRow leading={<AppIcon icon={Fingerprint} tone="blue" size={30} />} title={t("settings.account.passkeys.title")}
        subtitle={t("settings.account.passkeys.rowHint")}
        trailing={list.data && <Badge tone={count > 0 ? "success" : "neutral"}>{String(count)}</Badge>}
        onClick={() => setOpen(true)} />
      {open && <PasskeysDialog onClose={() => setOpen(false)} onChanged={() => void list.reload()} />}
    </>
  );
}
