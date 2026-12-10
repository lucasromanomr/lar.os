import { Server } from "@/design/icons";
import type { SambaStatusDto } from "@/api/generated/SambaStatusDto";
import { AppIcon, Badge, type BadgeTone, ListGroup, ListRow } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Sharing.module.css";

type View = { tone: BadgeTone; label: MessageKey; hint: MessageKey | null; code: string | null };

function view(status: SambaStatusDto): View {
  if (!status.installed) return { tone: "neutral", label: "settings.sharing.samba.missing", hint: "settings.sharing.samba.missingHint", code: "sudo apt install samba" };
  if (status.needsInclude) {
    return { tone: "warning", label: "settings.sharing.samba.needsInclude", hint: "settings.sharing.samba.includeHint", code: `include = ${status.configPath}` };
  }
  if (!status.running) return { tone: "warning", label: "settings.sharing.samba.stopped", hint: "settings.sharing.samba.stoppedHint", code: null };
  return { tone: "success", label: "settings.sharing.samba.running", hint: null, code: null };
}

/** Whether Samba can serve the shares, and the one line to add when it cannot yet. */
export function SambaGroup({ status }: { status: SambaStatusDto }) {
  const v = view(status);
  const footer = v.hint ? (
    <>
      {t(v.hint)}
      {v.code && <code className={`${styles.code} sq`}>{v.code}</code>}
    </>
  ) : undefined;
  return (
    <ListGroup footer={footer}>
      <ListRow
        leading={<AppIcon icon={Server} tone="indigo" size={30} />}
        title={t("settings.sharing.samba")}
        subtitle={t("settings.sharing.samba.subtitle")}
        trailing={<Badge tone={v.tone} dot>{t(v.label)}</Badge>}
      />
    </ListGroup>
  );
}
