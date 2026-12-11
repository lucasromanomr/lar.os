import { useState } from "react";
import type { AuthUser } from "@/api/contracts";
import { passkeysApi } from "@/api/passkeys";
import { Button } from "@/design";
import { Fingerprint } from "@/design/icons";
import { t } from "@/i18n";
import { authErrorKey } from "./authError";
import { isCancelled, passkeysAvailable, signInWithPasskey } from "./passkeyCeremony";

type Props = { onDone: (user: AuthUser) => void; onError: (message: string) => void };

/** "Sign in with a passkey" under the password form; hidden where the page can't use passkeys. */
export function PasskeyButton({ onDone, onError }: Props) {
  const [busy, setBusy] = useState(false);
  if (!passkeysAvailable()) return null;
  const signIn = async () => {
    setBusy(true);
    try {
      const options = await passkeysApi.signInOptions();
      onDone(await passkeysApi.signIn(await signInWithPasskey(options)));
    } catch (error) {
      if (!isCancelled(error)) onError(t(authErrorKey(error)));
      setBusy(false);
    }
  };
  return (
    <Button variant="plain" icon={<Fingerprint aria-hidden="true" />} disabled={busy} onClick={() => void signIn()}>
      {t("auth.passkey")}
    </Button>
  );
}
