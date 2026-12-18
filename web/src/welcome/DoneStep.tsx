import { Archive, ChevronRight, Folder, NotebookPen, ShoppingBag } from "@/design/icons";
import { cx } from "@/design";
import { t } from "@/i18n";
import styles from "./Welcome.module.css";

const CHOICES = [
  { id: "tutorials", icon: NotebookPen },
  { id: "files", icon: Folder },
  { id: "store", icon: ShoppingBag },
  { id: "backups", icon: Archive },
] as const;

/** An app or settings page that can be opened when the wizard finishes. */
export type WelcomeDestination = (typeof CHOICES)[number]["id"];

/** Last step: what to try first. */
export function DoneStep({ onChoose }: { onChoose: (destination: WelcomeDestination) => void }) {
  return (
    <div className={styles.choices}>
      {CHOICES.map(({ id, icon: Icon }) => (
        <button key={id} type="button" className={cx(styles.choice, "sq")} onClick={() => onChoose(id)}>
          <span className={styles.choiceLabel}><Icon aria-hidden="true" />{t(`welcome.done.${id}`)}</span>
          <ChevronRight aria-hidden="true" />
        </button>
      ))}
    </div>
  );
}
