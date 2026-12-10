import { Sparkles } from "@/design/icons";
import { useState } from "react";
import type { UpdateChannelDto } from "@/api/generated/UpdateChannelDto";
import { AppIcon, ListGroup, ListRow, Segmented } from "@/design";
import { t } from "@/i18n";
import { patchServerSettings } from "@/shell/common/serverSettings";
import { errorMessageKey } from "../errorMessage";
import styles from "./General.module.css";

/** "Software update": which release channel the updater will follow. */
export function UpdateChannelGroup({ channel }: { channel: UpdateChannelDto | undefined }) {
  const [error, setError] = useState<string | null>(null);
  const options = [
    { value: "stable", label: t("settings.general.channel.stable") },
    { value: "beta", label: t("settings.general.channel.beta") },
  ] as const;
  const change = (next: UpdateChannelDto) => {
    setError(null);
    patchServerSettings({ updateChannel: next }).catch((cause: unknown) => setError(t(errorMessageKey(cause))));
  };
  return (
    <ListGroup title={t("settings.general.update")} footer={error ? <span className={styles.error}>{error}</span> : t("settings.general.channel.hint")}>
      <ListRow
        leading={<AppIcon icon={Sparkles} tone="blue" size={30} />}
        title={t("settings.general.channel")}
        trailing={channel ? <Segmented label={t("settings.general.channel")} options={options} value={channel} onChange={change} /> : "…"}
      />
    </ListGroup>
  );
}
