import { useState } from "react";
import { AppIcon, ListGroup, ListRow } from "@/design";
import { KeyRound } from "@/design/icons";
import { t } from "@/i18n";
import { PasswordDialog } from "./PasswordDialog";
import { PasskeysRow } from "./passkeys/PasskeysRow";
import { TwoFactorRow } from "./twoFactor/TwoFactorRow";

/** Sign-in security: the password, two-factor codes and passkeys. */
export function SecurityGroup({ username, onPasswordChanged }: { username: string; onPasswordChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [changed, setChanged] = useState(false);
  return (
    <ListGroup anchor="settings.account.security" title={t("settings.account.security")}
      footer={changed ? t("settings.account.password.changed") : t("settings.account.password.hint")}>
      <ListRow leading={<AppIcon icon={KeyRound} tone="graphite" size={30} />} title={t("settings.account.password.change")}
        onClick={() => setOpen(true)} />
      <TwoFactorRow />
      <PasskeysRow />
      {open && <PasswordDialog username={username} onClose={() => setOpen(false)} onChanged={() => {
        setOpen(false);
        setChanged(true);
        onPasswordChanged();
      }} />}
    </ListGroup>
  );
}
