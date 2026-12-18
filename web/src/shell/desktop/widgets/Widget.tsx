import type { IconComponent } from "@/design/icons";
import type { ReactNode } from "react";
import { AppIcon, type Tone, cx } from "@/design";
import { useWidgetLook } from "./widgetLook";
import styles from "./Widgets.module.css";

type Props = {
  icon: IconComponent;
  /** The kind's own colour; the user's pick, when there is one, wins. */
  tone: Tone;
  title: string;
  /** A picture to show instead of the icon (an app's own icon). */
  picture?: string;
  /** Put a status overlay on the header icon without using space in the widget body. */
  renderIcon?: (icon: ReactNode) => ReactNode;
  /** Text at the right of the heading. */
  aside?: ReactNode;
  children: ReactNode;
};

/**
 * The frame of every widget: a coloured icon, a title and the content. Glass (with a faint glow
 * of its colour), tinted (filled with the colour, white text) or clear (no background, text
 * shadowed so it reads on any wallpaper), as the widget is set.
 */
export function Widget({ icon: Icon, tone, title, picture, renderIcon, aside, children }: Props) {
  const look = useWidgetLook();
  const colour = look.tone ?? tone;
  const icon = look.style === "glass" || picture ? <AppIcon icon={Icon} tone={colour} size={20} src={picture} /> : <Icon className={styles.glyph} aria-hidden="true" />;
  return (
    <section className={cx(styles.widget, look.style === "glass" && "material", "sq")} data-tone={colour} data-style={look.style} data-size={look.size} aria-label={title}>
      <header className={styles.head}>
        {renderIcon ? renderIcon(icon) : icon}
        <h3 className={styles.title}>{title}</h3>
        {aside && <span className={styles.aside}>{aside}</span>}
      </header>
      <div className={styles.content}>{children}</div>
    </section>
  );
}
