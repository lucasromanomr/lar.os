import { type FormEvent, useState } from "react";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "./Network.module.css";
import { needsPassword, ssidValid, wifiPasswordProblem } from "./wifi";

export type JoinRequest = { ssid: string; password?: string; hidden: boolean };

type Props = {
  /** The network picked from the list, or `null` to type the name of a hidden one. */
  network: WifiNetworkDto | null;
  onCancel: () => void;
  onJoin: (request: JoinRequest) => void;
};

function passwordError(password: string, required: boolean): string | undefined {
  if (!required && password === "") return undefined;
  const problem = wifiPasswordProblem(password);
  return problem ? t(`settings.network.join.password.${problem}`) : undefined;
}

/** Asks what joining needs: the password of a new secured network, or a hidden network's name. */
export function JoinDialog({ network, onCancel, onJoin }: Props) {
  const hidden = network === null;
  const [ssid, setSsid] = useState(network?.ssid ?? "");
  const [password, setPassword] = useState("");
  const [submitted, setSubmitted] = useState(false);
  const askPassword = hidden || needsPassword(network);
  // The SSID is sent byte for byte: spaces around it are part of a network's name.
  const ssidError = hidden && !ssidValid(ssid) ? t("settings.network.join.ssidInvalid") : undefined;
  const pwdError = askPassword ? passwordError(password, !hidden) : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    setSubmitted(true);
    if (ssidError || pwdError) return;
    onJoin({ ssid, password: askPassword && password !== "" ? password : undefined, hidden });
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onCancel()}
      title={hidden ? t("settings.network.join.hiddenTitle") : t("settings.network.join.title", { ssid })}
      description={t("settings.network.join.hint")}
      actions={
        <>
          <Button onClick={onCancel}>{t("settings.network.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-wifi-join">{t("settings.network.wifi.join")}</Button>
        </>
      }
    >
      <form id="lar-wifi-join" className={styles.form} onSubmit={submit} noValidate>
        {hidden && (
          <TextField label={t("settings.network.join.ssid")} value={ssid} autoFocus autoComplete="off"
            onChange={(e) => setSsid(e.currentTarget.value)} error={submitted ? ssidError : undefined} />
        )}
        {askPassword && (
          <TextField label={t("settings.network.join.password")} type="password" value={password} autoFocus={!hidden}
            autoComplete="new-password" onChange={(e) => setPassword(e.currentTarget.value)}
            error={submitted ? pwdError : undefined} />
        )}
        {hidden && <p className={styles.note}>{t("settings.network.join.hiddenHint")}</p>}
      </form>
    </Dialog>
  );
}
