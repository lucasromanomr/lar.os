import { useCallback, useState } from "react";
import { apiTokensApi } from "@/api/apiTokens";
import type { ApiTokenDto } from "@/api/generated/ApiTokenDto";
import { AppIcon, Button, Dialog, ListGroup, ListRow } from "@/design";
import { Plus } from "@/design/icons";
import { t } from "@/i18n";
import { useNow } from "@/shell/common/useNow";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { NewTokenDialog } from "./NewTokenDialog";
import { TokenOptionsDialog } from "./TokenOptionsDialog";
import { TokenRow } from "./TokenRow";

/** One's own API tokens, a button to make one, and revoking with a confirmation. */
export function TokensGroup() {
  const tokens = useResource(useCallback(() => apiTokensApi.list(), []));
  const action = useAction();
  const now = useNow(60_000).getTime();
  const [making, setMaking] = useState(false);
  const [revoking, setRevoking] = useState<ApiTokenDto | null>(null);
  const [editing, setEditing] = useState<ApiTokenDto | null>(null);
  const revoke = (token: ApiTokenDto) => {
    setRevoking(null);
    void action.run(`revoke:${token.id}`, async () => {
      await apiTokensApi.revoke(token.id);
      tokens.set((list) => list?.filter((x) => x.id !== token.id) ?? null);
    });
  };
  const footer = action.error ?? (tokens.failed ? t("settings.api.loadFailed") : t("settings.api.hint"));
  return (
    <ListGroup anchor="settings.api.tokens" title={t("settings.api.tokens")} footer={footer}>
      {tokens.data?.map((token) => (
        <TokenRow key={token.id} token={token} now={now} busy={action.busy !== null} onRevoke={() => setRevoking(token)}
          onEdit={token.scope === "act" ? () => setEditing(token) : undefined} />
      ))}
      {tokens.data?.length === 0 && <ListRow title={t("settings.api.empty")} />}
      <ListRow leading={<AppIcon icon={Plus} tone="green" size={30} />} title={t("settings.api.new")} onClick={() => setMaking(true)} />
      {making && <NewTokenDialog onClose={() => setMaking(false)}
        onMade={(token) => tokens.set((list) => [token, ...(list ?? [])])} />}
      {editing && <TokenOptionsDialog token={editing} onClose={() => setEditing(null)}
        onChanged={(changed) => tokens.set((list) => list?.map((x) => (x.id === changed.id ? changed : x)) ?? null)} />}
      {revoking && (
        <Dialog open onOpenChange={(open) => !open && setRevoking(null)} title={t("settings.api.revoke.title", { name: revoking.name })}
          description={t("settings.api.revoke.hint")}
          actions={<>
            <Button onClick={() => setRevoking(null)}>{t("common.cancel")}</Button>
            <Button variant="danger" onClick={() => revoke(revoking)}>{t("settings.api.revoke")}</Button>
          </>} />
      )}
    </ListGroup>
  );
}
