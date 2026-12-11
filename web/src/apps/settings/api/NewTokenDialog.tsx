import { type FormEvent, useState } from "react";
import { apiTokensApi } from "@/api/apiTokens";
import type { ApiTokenDto } from "@/api/generated/ApiTokenDto";
import type { ApiTokenScopeDto } from "@/api/generated/ApiTokenScopeDto";
import type { CreatedApiTokenDto } from "@/api/generated/CreatedApiTokenDto";
import { Button, Dialog, Segmented, Select, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "../account/Account.module.css";
import { useAction } from "../useAction";
import { SecretView } from "./SecretView";
import { TokenOptionsFields } from "./TokenOptionsFields";
import { LIFETIMES, lifetimeText, scopeKey } from "./tokenText";

const SCOPES: readonly ApiTokenScopeDto[] = ["read", "act"];
const NEVER = "never";

/** Makes a token (name, what it may do, how long it lasts), then shows its secret once. */
export function NewTokenDialog({ onClose, onMade }: { onClose: () => void; onMade: (token: ApiTokenDto) => void }) {
  const [name, setName] = useState("");
  const [scope, setScope] = useState<ApiTokenScopeDto>("read");
  const [lifetime, setLifetime] = useState("90");
  const [options, setOptions] = useState({ simulate: false, confirmAll: false });
  const [made, setMade] = useState<CreatedApiTokenDto | null>(null);
  const action = useAction();
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    const days = lifetime === NEVER ? null : Number(lifetime);
    void action.run("make", async () => {
      const created = await apiTokensApi.create({ name, scope, days, ...(scope === "act" ? options : { simulate: false, confirmAll: false }) });
      setMade(created);
      onMade(created.token);
    });
  };
  const lifetimes = LIFETIMES.map((days) => {
    const text = lifetimeText(days);
    return { value: days === null ? NEVER : String(days), label: t(text.key, text.vars) };
  });
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t(made ? "settings.api.made.title" : "settings.api.new")}
      description={made ? undefined : t("settings.api.new.hint")}
      actions={made ? <Button variant="primary" onClick={onClose}>{t("common.close")}</Button> : <>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={action.busy !== null || !name.trim()} onClick={() => submit()}>{t("settings.api.new.confirm")}</Button>
      </>}>
      {made ? <SecretView made={made} /> : (
        <form className={styles.form} onSubmit={submit}>
          <TextField label={t("settings.api.name")} placeholder={t("settings.api.name.placeholder")} value={name} maxLength={60}
            autoComplete="off" onChange={(e) => setName(e.target.value)} />
          <Segmented label={t("settings.api.scope")} value={scope} onChange={setScope}
            options={SCOPES.map((s) => ({ value: s, label: t(scopeKey(s)) }))} />
          <p className={styles.hint}>{t(scope === "act" ? "settings.api.scope.act.hint" : "settings.api.scope.read.hint")}</p>
          {scope === "act" && <TokenOptionsFields value={options} onChange={setOptions} />}
          <Select label={t("settings.api.lifetime")} value={lifetime} onChange={setLifetime} options={lifetimes} />
          {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
          <button type="submit" aria-label={t("settings.api.new.confirm")} hidden />
        </form>
      )}
    </Dialog>
  );
}
