import { useRef, useState } from "react";
import { Button, EmptyState, IconButton, LoadingView } from "@/design";
import { ChevronLeft, Keyboard, Maximize2, Monitor, RefreshCw } from "@/design/icons";
import { t } from "@/i18n";
import styles from "./VmConsole.module.css";
import { type ConsoleStatus, useRfb } from "./useRfb";

type Props = { name: string; onBack: () => void };

function Overlay({ status, onRetry }: { status: ConsoleStatus; onRetry: () => void }) {
  if (status === "connected") return null;
  if (status === "connecting") return <LoadingView className={styles.overlay} label={t("vms.console.connecting")} />;
  return (
    <EmptyState className={styles.overlay} icon={Monitor}
      title={t(status === "closed" ? "vms.console.closed" : "vms.console.failed")}
      description={t("vms.console.failed.hint")}
      actions={<Button icon={<RefreshCw aria-hidden="true" />} onClick={onRetry}>{t("vms.console.reconnect")}</Button>} />
  );
}

/** A machine's screen in the app, through noVNC: keyboard, mouse and touch go to the machine. */
export function VmConsole({ name, onBack }: Props) {
  const [attempt, setAttempt] = useState(0);
  return <Session key={attempt} name={name} onBack={onBack} onRetry={() => setAttempt((n) => n + 1)} />;
}

/** One connection; reconnecting mounts a new one. */
function Session({ name, onBack, onRetry }: Props & { onRetry: () => void }) {
  const frame = useRef<HTMLDivElement>(null);
  const screen = useRef<HTMLDivElement>(null);
  const rfb = useRfb(screen, name);
  const connected = rfb.status === "connected";
  const canFullscreen = typeof document !== "undefined" && document.fullscreenEnabled;
  return (
    <div className={styles.console} ref={frame}>
      <div className={styles.toolbar}>
        <IconButton label={t("vms.console.back")} variant="ghost" onClick={onBack}><ChevronLeft aria-hidden="true" /></IconButton>
        <h2 className={styles.title}>{name}</h2>
        <Button size="sm" variant="secondary" icon={<Keyboard aria-hidden="true" />} disabled={!connected} onClick={rfb.ctrlAltDel}>
          {t("vms.console.ctrlAltDel")}
        </Button>
        {canFullscreen && (
          <IconButton label={t("vms.console.fullscreen")} variant="ghost" onClick={() => void frame.current?.requestFullscreen()}>
            <Maximize2 aria-hidden="true" />
          </IconButton>
        )}
      </div>
      <div className={styles.stage}>
        <div className={styles.screen} ref={screen} data-allow-zoom="false" />
        <Overlay status={rfb.status} onRetry={onRetry} />
      </div>
    </div>
  );
}
