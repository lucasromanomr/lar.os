import { t } from "@/i18n";
import styles from "./Grabber.module.css";

/** The bar at the bottom of a full-screen window: a tap or an upward swipe shows the Dock. */
export function Grabber({ onShow }: { onShow: () => void }) {
  return (
    <button
      type="button"
      className={styles.grabber}
      aria-label={t("shell.showDock")}
      onClick={onShow}
      onPointerDown={(event) => {
        const startY = event.clientY;
        const target = event.currentTarget;
        const move = (e: PointerEvent) => {
          if (startY - e.clientY < 16) return;
          target.removeEventListener("pointermove", move);
          onShow();
        };
        target.setPointerCapture(event.pointerId);
        target.addEventListener("pointermove", move);
        target.addEventListener("pointerup", () => target.removeEventListener("pointermove", move), { once: true });
      }}
    >
      <span aria-hidden="true" />
    </button>
  );
}
