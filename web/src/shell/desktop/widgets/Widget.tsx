import type { IconComponent } from "@/design/icons";
import type { ReactNode } from "react";
import { AppIcon, type Tone, cx } from "@/design";
import styles from "./Widgets.module.css";

type Props = {
  icon: IconComponent;
  tone: Tone;
  title: string;
  /** Text at the right of the heading. */
  aside?: ReactNode;
  children: ReactNode;
};

/** Glass card with a coloured icon, a title and a faint glow of its colour; the frame of every desktop widget. */
export function Widget({ icon, tone, title, aside, children }: Props) {
  return (
    <section className={cx(styles.widget, "material", "sq")} data-tone={tone} aria-label={title}>
      <header className={styles.head}>
        <AppIcon icon={icon} tone={tone} size={20} />
        <h3 className={styles.title}>{title}</h3>
        {aside && <span className={styles.aside}>{aside}</span>}
      </header>
      <div className={styles.content}>{children}</div>
    </section>
  );
}
