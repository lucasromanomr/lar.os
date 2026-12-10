import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Panel.module.css";

/** Inset rounded content area that scrolls: the body of apps without a sidebar. */
export function Panel({ children, className }: { children: ReactNode; className?: string }) {
  return <main className={cx(styles.panel, "sq", className)}>{children}</main>;
}
