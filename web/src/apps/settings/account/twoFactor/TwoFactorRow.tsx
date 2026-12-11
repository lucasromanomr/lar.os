import { useCallback, useState } from "react";
import { twoFactorApi } from "@/api/twoFactor";
import { AppIcon, Badge, ListRow } from "@/design";
import { ShieldCheck } from "@/design/icons";
import { t } from "@/i18n";
import { useResource } from "../../useResource";
import { ManageDialog } from "./ManageDialog";
import { SetupDialog } from "./SetupDialog";

/** The two-factor row of Sign-in and security: its state, and the dialog to turn it on or manage it. */
export function TwoFactorRow() {
  const status = useResource(useCallback(() => twoFactorApi.status(), []));
  const [open, setOpen] = useState(false);
  const on = status.data?.enabled === true;
  const reload = () => void status.reload();
  return (
    <>
      <ListRow leading={<AppIcon icon={ShieldCheck} tone="green" size={30} />} title={t("settings.account.twoFactor.row")}
        subtitle={t(on ? "settings.account.twoFactor.onHint" : "settings.account.twoFactor.offHint")}
        trailing={status.data && <Badge tone={on ? "success" : "neutral"}>{t(on ? "settings.account.twoFactor.on" : "settings.account.twoFactor.off")}</Badge>}
        onClick={status.data ? () => setOpen(true) : undefined} />
      {open && status.data && (on
        ? <ManageDialog status={status.data} onClose={() => setOpen(false)} onChanged={reload} />
        : <SetupDialog onClose={() => setOpen(false)} onDone={() => {
          setOpen(false);
          reload();
        }} />)}
    </>
  );
}
