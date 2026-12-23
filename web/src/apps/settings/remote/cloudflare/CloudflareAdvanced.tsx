import { useState } from "react";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { certificatesApi, cloudflareApi } from "@/api/remoteAccess";
import { Button, ListRow } from "@/design";
import { t } from "@/i18n";
import { attempt } from "../attempt";
import { SecretDialog } from "../SecretDialog";

/** Preserves the manual connector and key settings under Advanced. */
export function CloudflareAdvanced({ tunnel, onSaved, onKeySaved }: {
  tunnel: TunnelDto;
  onSaved: (next: TunnelDto) => void;
  onKeySaved: () => void;
}) {
  const [editing, setEditing] = useState<"tunnel" | "key" | null>(null);
  const close = () => setEditing(null);
  return <>
    <ListRow title={t("cloudflareConnect.manual")} subtitle={t("settings.remote.tunnel.tokenHint")}
      trailing={<Button size="sm" onClick={() => setEditing("tunnel")}>
        {t(tunnel.configured ? "settings.remote.replace" : "settings.remote.turnOn")}
      </Button>} />
    {tunnel.credential !== "oauth" && <ListRow title={t("settings.remote.cloudflareToken")}
      subtitle={t(tunnel.apiTokenConfigured ? "settings.remote.cloudflareToken.saved" : "settings.remote.cloudflareToken.missing")}
      trailing={<Button size="sm" onClick={() => setEditing("key")}>
        {t(tunnel.apiTokenConfigured ? "settings.remote.replace" : "settings.remote.add")}
      </Button>} />}
    {editing === "tunnel" && <SecretDialog title={t("cloudflareConnect.manual")} label={t("settings.remote.tunnel.token")}
      hint={t("settings.remote.tunnel.tokenHint")} onCancel={close} onSave={async (token) => {
        const error = await attempt(async () => onSaved(await cloudflareApi.setTunnel(token)));
        if (!error) close();
        return error;
      }} />}
    {editing === "key" && <SecretDialog title={t("settings.remote.cloudflareToken")} label={t("settings.remote.cloudflareToken.label")}
      hint={t("settings.remote.cloudflareToken.hint")} onCancel={close} onSave={async (token) => {
        const error = await attempt(() => certificatesApi.saveCloudflareToken(token));
        if (!error) {
          close();
          onKeySaved();
        }
        return error;
      }} />}
  </>;
}
