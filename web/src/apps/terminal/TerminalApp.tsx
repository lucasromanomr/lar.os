import "@xterm/xterm/css/xterm.css";
import { RotateCcw, TerminalSquare } from "@/design/icons";
import { useRef, useState } from "react";
import { Button, EmptyState, Panel, Spinner } from "@/design";
import { t } from "@/i18n";
import { useTerminalSession } from "./useTerminalSession";
import styles from "./Terminal.module.css";

/** A shell on the server in a window; a new session starts after the old one exits. */
export function TerminalApp() {
  const [attempt, setAttempt] = useState(0);
  return <Session key={attempt} onRestart={() => setAttempt((n) => n + 1)} />;
}

function Session({ onRestart }: { onRestart: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const state = useTerminalSession(host);
  const restart = <Button variant="primary" icon={<RotateCcw aria-hidden="true" />} onClick={onRestart}>{t("terminal.newSession")}</Button>;
  return (
    <Panel className={styles.panel}>
      <div ref={host} className={styles.host} hidden={state.kind === "failed"} />
      {state.kind === "connecting" && <Spinner label={t("common.loading")} className={styles.overlay} />}
      {state.kind === "failed" && <EmptyState icon={TerminalSquare} title={t("terminal.failed")} description={t("terminal.failedHint")} actions={restart} />}
      {state.kind === "exited" && (
        <div className={`${styles.exited} material`}>
          <span>{state.code === null ? t("terminal.closed") : t("terminal.exited", { code: state.code })}</span>
          {restart}
        </div>
      )}
    </Panel>
  );
}
