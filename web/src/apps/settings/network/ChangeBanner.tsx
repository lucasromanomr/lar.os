import { CircleAlert, CircleCheck, RotateCcw, ShieldCheck } from "@/design/icons";
import type { IconComponent } from "@/design/icons";
import { Button, Card, ProgressBar } from "@/design";
import { t } from "@/i18n";
import styles from "./Network.module.css";
import type { ChangeState } from "./useNetworkChange";

type Props = { state: ChangeState; onAbandon: () => void; onDismiss: () => void };

type Look = { icon: IconComponent; tone: "accent" | "success" | "warning" | "danger"; title: string; text: string };

function look(state: ChangeState): Look | null {
  switch (state.phase) {
    case "applying":
      return { icon: ShieldCheck, tone: "accent", title: t("settings.network.change.applying"), text: t("settings.network.change.applyingHint") };
    case "confirming":
      return state.abandoned
        ? { icon: RotateCcw, tone: "warning", title: t("settings.network.change.undoing"), text: t("settings.network.change.undoingHint", { seconds: state.secondsLeft }) }
        : { icon: ShieldCheck, tone: "accent", title: t("settings.network.change.keep"), text: t("settings.network.change.keepHint", { seconds: state.secondsLeft }) };
    case "kept":
      return { icon: CircleCheck, tone: "success", title: t("settings.network.change.kept"), text: t("settings.network.change.keptHint") };
    case "undone":
      return { icon: RotateCcw, tone: "warning", title: t("settings.network.change.undone"), text: t("settings.network.change.undoneHint") };
    case "failed":
      return { icon: CircleAlert, tone: "danger", title: t("settings.network.change.failed"), text: t(state.errorKey) };
    default:
      return null;
  }
}

/**
 * Status of the network change in flight: the countdown while LarOS confirms it can still reach
 * the browser, then whether the change stayed or was rolled back.
 */
export function ChangeBanner({ state, onAbandon, onDismiss }: Props) {
  const view = look(state);
  if (!view) return null;
  const Icon = view.icon;
  const confirming = state.phase === "confirming";
  return (
    <Card padding="md" className={styles.banner} role="status" aria-live="polite">
      <Icon className={styles.bannerIcon} data-tone={view.tone} aria-hidden="true" />
      <div className={styles.bannerBody}>
        <p className={styles.bannerTitle}>{view.title}</p>
        <p className={styles.bannerText}>{view.text}</p>
        {confirming && (
          <ProgressBar kind="accent" label={t("settings.network.change.timeLeft")} percent={(state.secondsLeft / Math.max(1, state.total)) * 100} />
        )}
        <div className={styles.bannerActions}>
          {confirming && !state.abandoned && (
            <Button size="sm" variant="danger" icon={<RotateCcw aria-hidden="true" />} onClick={onAbandon}>
              {t("settings.network.change.undoNow")}
            </Button>
          )}
          {(state.phase === "kept" || state.phase === "undone" || state.phase === "failed") && (
            <Button size="sm" onClick={onDismiss}>{t("settings.network.dismiss")}</Button>
          )}
        </div>
      </div>
    </Card>
  );
}
