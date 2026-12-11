import type { ApiTokenDto } from "@/api/generated/ApiTokenDto";
import { AppIcon, Button, ListRow } from "@/design";
import { Bot } from "@/design/icons";
import { locale, t } from "@/i18n";
import type { Text } from "../account/sessionText";
import styles from "./Api.module.css";
import { expiryText, isExpired, lastUseText, modeKey, scopeKey } from "./tokenText";

const say = (text: Text) => t(text.key, text.vars);

/** One token: name, what it may do (and how, for tokens that act; tapping those edits it), when it expires and was last used, and a revoke button. */
export function TokenRow({ token, now, busy, onRevoke, onEdit }: {
  token: ApiTokenDto; now: number; busy: boolean; onRevoke: () => void; onEdit?: () => void;
}) {
  const mode = modeKey(token);
  const scope = mode ? `${t(scopeKey(token.scope))} · ${t(mode)}` : t(scopeKey(token.scope));
  // Two short lines rather than one long one, so nothing is cut on a phone.
  const subtitle = (
    <>
      <span className={styles.line}>{`${scope} · ${say(expiryText(token, now, locale))}`}</span>
      <span className={styles.line}>{`${say(lastUseText(token, now, locale))} · …${token.hint}`}</span>
    </>
  );
  const tone = isExpired(token, now) ? "graphite" : token.scope === "act" ? "orange" : "blue";
  return (
    <ListRow leading={<AppIcon icon={Bot} tone={tone} size={30} />} title={token.name} subtitle={subtitle} onClick={onEdit}
      trailing={<Button size="sm" disabled={busy} onClick={onRevoke} aria-label={t("settings.api.revokeOne", { name: token.name })}>
        {t("settings.api.revoke")}</Button>} />
  );
}
