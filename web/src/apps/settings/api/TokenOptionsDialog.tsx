import { useState } from "react";
import { apiTokensApi } from "@/api/apiTokens";
import type { ApiTokenDto } from "@/api/generated/ApiTokenDto";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import styles from "../account/Account.module.css";
import { useAction } from "../useAction";
import { type TokenOptions, TokenOptionsFields } from "./TokenOptionsFields";

/** Changes how a token's changes are handled; each switch is saved at once. */
export function TokenOptionsDialog({ token, onClose, onChanged }: {
  token: ApiTokenDto; onClose: () => void; onChanged: (token: ApiTokenDto) => void;
}) {
  const [value, setValue] = useState<TokenOptions>({ simulate: token.simulate, confirmAll: token.confirmAll, skipApproval: token.skipApproval });
  const action = useAction();
  const save = (next: TokenOptions) => {
    setValue(next);
    void action.run("options", async () => onChanged(await apiTokensApi.setOptions(token.id, next)));
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={token.name} description={t("settings.api.options.hint")}
      actions={<Button variant="primary" onClick={onClose}>{t("common.close")}</Button>}>
      <div className={styles.form}>
        <TokenOptionsFields value={value} disabled={action.busy !== null} onChange={save} />
        {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
      </div>
    </Dialog>
  );
}
