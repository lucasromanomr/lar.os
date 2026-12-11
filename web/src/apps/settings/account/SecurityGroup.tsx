import { useState } from "react";
import { AppIcon, ListGroup, ListRow } from "@/design";
import { KeyRound } from "@/design/icons";
import { t } from "@/i18n";
import { PasswordDialog } from "./PasswordDialog";
import { TwoFactorRow } from "./twoFactor/TwoFactorRow";

/** Sign-in security: the password and two-factor; passkeys join this group next. */
export function SecurityGroup({ username, onPasswordChanged }: { username: string; onPasswordChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [changed, setChanged] = useState(false);
  return (
    <ListGroup title={t("settings.account.security")}
      footer={changed ? t("settings.account.password.changed") : t("settings.account.password.hint")}>
      <ListRow leading={<AppIcon icon={KeyRound} tone="graphite" size={30} />} title={t("settings.account.password.change")}
        onClick={() => setOpen(true)} />
      <TwoFactorRow />
      {open && <PasswordDialog username={username} onClose={() => setOpen(false)} onChanged={() => {
        setOpen(false);
        setChanged(true);
        onPasswordChanged();
      }} />}
    </ListGroup>
  );
}
