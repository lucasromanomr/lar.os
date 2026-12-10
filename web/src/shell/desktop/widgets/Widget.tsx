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
  /** small = one column square, wide = two columns. */
  size?: "small" | "wide";
  children: ReactNode;
};

/** Glass card with a coloured icon and a title; the frame shared by every desktop widget. */
export function Widget({ icon, tone, title, aside, size = "small", children }: Props) {
  return (
    <section className={cx(styles.widget, styles[size], "material", "sq")} aria-label={title}>
      <header className={styles.head}>
        <AppIcon icon={icon} tone={tone} size={22} />
        <h3 className={styles.title}>{title}</h3>
        {aside && <span className={styles.aside}>{aside}</span>}
      </header>
      <div className={styles.content}>{children}</div>
    </section>
  );
}
