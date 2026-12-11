import { useCallback } from "react";
import type { PasskeyDto } from "@/api/generated/PasskeyDto";
import { passkeysApi } from "@/api/passkeys";
import { createPasskey, isCancelled, passkeysAvailable } from "@/auth/passkeyCeremony";
import { Button, Dialog, IconButton, ListGroup, ListRow } from "@/design";
import { Trash2 } from "@/design/icons";
import { locale, t } from "@/i18n";
import { useAction } from "../../useAction";
import { useResource } from "../../useResource";
import { passkeyName } from "./passkeyName";
import styles from "../twoFactor/TwoFactor.module.css";

/** "Made 10 Dec · last used 2 h ago"-style line, plus where it works when that is another name. */
function subtitle(passkey: PasskeyDto, host: string): string {
  const date = (iso: string) => new Date(iso).toLocaleDateString(locale, { day: "numeric", month: "short", year: "numeric" });
  const made = t("settings.account.passkeys.made", { date: date(passkey.createdAt) });
  const where = passkey.rpId === host ? "" : ` · ${t("settings.account.passkeys.worksOn", { host: passkey.rpId })}`;
  return made + where;
}

/** The user's passkeys: add one on this device, or remove one. */
export function PasskeysDialog({ onClose, onChanged }: { onClose: () => void; onChanged: (count: number) => void }) {
  const list = useResource(useCallback(() => passkeysApi.list(), []));
  const action = useAction();
  const host = globalThis.location?.hostname ?? "";
  const available = passkeysAvailable();
  const update = (next: PasskeyDto[]) => {
    list.set(next);
    onChanged(next.length);
  };
  const add = () => void action.run("add", async () => {
    try {
      const options = await passkeysApi.registerOptions();
      const made = await createPasskey(options);
      const passkey = await passkeysApi.register({ ceremony: options.ceremony, ...made, name: passkeyName(navigator.userAgent) });
      update([...(list.data ?? []), passkey]);
    } catch (error) {
      if (!isCancelled(error)) throw error;
    }
  });
  const remove = (passkey: PasskeyDto) => void action.run(`remove:${passkey.id}`, async () => {
    await passkeysApi.remove(passkey.id);
    update((list.data ?? []).filter((p) => p.id !== passkey.id));
  });
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.account.passkeys.title")}
      description={t("settings.account.passkeys.hint", { host })}
      actions={<>
        <Button onClick={onClose}>{t("settings.account.twoFactor.done")}</Button>
        <Button variant="primary" disabled={!available || action.busy !== null} onClick={add}>{t("settings.account.passkeys.add")}</Button>
      </>}>
      <div className={styles.body}>
        {(list.data?.length ?? 0) > 0 && (
          <ListGroup>
            {list.data?.map((passkey) => (
              <ListRow key={passkey.id} title={passkey.name} subtitle={subtitle(passkey, host)}
                trailing={<IconButton label={t("settings.account.passkeys.remove", { name: passkey.name })} variant="ghost"
                  disabled={action.busy !== null} onClick={() => remove(passkey)}><Trash2 aria-hidden="true" /></IconButton>} />
            ))}
          </ListGroup>
        )}
        {!available && <p className={styles.error}>{t("settings.account.passkeys.unavailable")}</p>}
        {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
      </div>
    </Dialog>
  );
}
