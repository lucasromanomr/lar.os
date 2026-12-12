import { CircleAlert, Server } from "@/design/icons";
import type { SambaStatusDto } from "@/api/generated/SambaStatusDto";
import { AppIcon, Badge, type BadgeTone, Button, ListGroup, ListRow } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { type SambaCardState, type SetupAttempt, sambaCardState } from "./sambaCard";
import styles from "./Sharing.module.css";

type Props = {
  status: SambaStatusDto;
  /** LarOS runs next to the existing installation (`LAR_TRIAL`), which still serves the shares; `null` while unknown. */
  trial: boolean | null;
  attempt: SetupAttempt;
  /** Runs "Set up automatically" (also "Try again"). */
  onSetUp: () => void;
};

const BADGES: Record<SambaCardState["kind"], { tone: BadgeTone; label: MessageKey }> = {
  missing: { tone: "neutral", label: "settings.sharing.samba.missing" },
  trial: { tone: "neutral", label: "settings.sharing.samba.trial" },
  needsSetup: { tone: "warning", label: "settings.sharing.samba.needsInclude" },
  settingUp: { tone: "accent", label: "settings.sharing.samba.settingUp" },
  failed: { tone: "danger", label: "settings.sharing.samba.failed" },
  stopped: { tone: "warning", label: "settings.sharing.samba.stopped" },
  running: { tone: "success", label: "settings.sharing.samba.running" },
};

/** Footer text (and command) for the states that need no action panel. */
function footer(state: SambaCardState) {
  if (state.kind === "missing") {
    return <>{t("settings.sharing.samba.missingHint")}<code className={`${styles.code} sq`}>sudo apt install samba</code></>;
  }
  if (state.kind === "stopped") return t("settings.sharing.samba.stoppedHint");
  if (state.kind === "trial") return t("settings.sharing.samba.trialHint");
  return undefined;
}

/** The setup panel: why, the button, and after a failure the manual line as a last resort. */
function SetupPanel({ state, onSetUp }: { state: SambaCardState; onSetUp: () => void }) {
  if (state.kind !== "needsSetup" && state.kind !== "settingUp" && state.kind !== "failed") return null;
  const failed = state.kind === "failed";
  return (
    <li className={styles.setup}>
      {failed ? (
        <p className={styles.setupError} role="alert">
          <CircleAlert aria-hidden="true" />
          <span>{t(`settings.sharing.samba.error.${state.reason}`)}</span>
        </p>
      ) : (
        <p className={styles.note}>{t("settings.sharing.samba.setupHint")}</p>
      )}
      <div className={styles.setupActions}>
        <Button size="sm" variant="primary" disabled={state.kind === "settingUp" || (state.kind === "needsSetup" && !state.ready)} onClick={onSetUp}>
          {t(failed ? "common.retry" : state.kind === "settingUp" ? "settings.sharing.samba.settingUp" : "settings.sharing.samba.setUp")}
        </Button>
      </div>
      {failed && (
        <details className={styles.manual}>
          <summary>{t("settings.sharing.samba.manual")}</summary>
          <p>{t(state.reason === "reloadFailed" ? "settings.sharing.samba.manualRestart" : "settings.sharing.samba.manualInclude")}</p>
          <code className={`${styles.code} sq`}>{state.manual}</code>
        </details>
      )}
    </li>
  );
}

/** Whether Samba serves the shares, with a one-click setup when it does not yet. */
export function SambaGroup({ status, trial, attempt, onSetUp }: Props) {
  const state = sambaCardState(status, trial, attempt);
  const badge = BADGES[state.kind];
  return (
    <ListGroup anchor="settings.sharing.samba" footer={footer(state)}>
      <ListRow
        leading={<AppIcon icon={Server} tone="indigo" size={30} />}
        title={t("settings.sharing.samba")}
        subtitle={t("settings.sharing.samba.subtitle")}
        trailing={<Badge tone={badge.tone} dot>{t(badge.label)}</Badge>}
      />
      <SetupPanel state={state} onSetUp={onSetUp} />
    </ListGroup>
  );
}
