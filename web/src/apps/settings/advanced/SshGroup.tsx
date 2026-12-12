import { useCallback, useState } from "react";
import type { SshSettingsDto } from "@/api/generated/SshSettingsDto";
import { sshApi } from "@/api/ssh";
import { AppIcon, Button, Dialog, ListGroup, ListRow, Toggle } from "@/design";
import { Shield, TerminalSquare } from "@/design/icons";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { sshStateKey, tailnetHintKey, tailnetLocked } from "./ssh";

/**
 * SSH: the OpenSSH server on or off, and limited to the tailnet. Turning it off asks first, since
 * it removes a way into the server (sessions already open stay, and the LarOS Terminal keeps working).
 */
export function SshGroup() {
  const ssh = useResource(useCallback(() => sshApi.get(), []));
  const action = useAction();
  const [askOff, setAskOff] = useState(false);
  const data = ssh.data;
  const apply = (next: SshSettingsDto) => {
    setAskOff(false);
    void action.run("ssh", async () => ssh.set(await sshApi.set(next)));
  };
  const busy = !data || action.busy !== null;
  const title = t("settings.advanced.ssh.server");
  const tailnetTitle = t("settings.advanced.ssh.tailnet");
  const footer = action.error ?? (ssh.failed ? t("settings.advanced.ssh.loadFailed") : t("settings.advanced.ssh.hint"));
  return (
    <ListGroup anchor="settings.advanced.ssh" title={t("settings.advanced.ssh")} footer={footer}>
      <ListRow leading={<AppIcon icon={TerminalSquare} tone="graphite" size={30} />} title={title}
        subtitle={data ? t(sshStateKey(data)) : undefined}
        trailing={<Toggle label={title} checked={data?.enabled ?? false} disabled={busy || !data?.installed}
          onChange={(on) => (on ? apply({ enabled: true, tailnetOnly: data?.tailnetOnly ?? false }) : setAskOff(true))} />} />
      <ListRow leading={<AppIcon icon={Shield} tone="blue" size={30} />} title={tailnetTitle}
        subtitle={data ? t(tailnetHintKey(data)) : undefined}
        trailing={<Toggle label={tailnetTitle} checked={data?.tailnetOnly ?? false} disabled={!data || busy || tailnetLocked(data)}
          onChange={(only) => data && apply({ enabled: data.enabled, tailnetOnly: only })} />} />
      {askOff && data && (
        <Dialog open onOpenChange={(open) => !open && setAskOff(false)} title={t("settings.advanced.ssh.off.title")}
          description={t("settings.advanced.ssh.off.hint")}
          actions={<>
            <Button onClick={() => setAskOff(false)}>{t("common.cancel")}</Button>
            <Button variant="danger" onClick={() => apply({ enabled: false, tailnetOnly: data.tailnetOnly })}>
              {t("settings.advanced.ssh.off.confirm")}
            </Button>
          </>} />
      )}
    </ListGroup>
  );
}
