import { Dialog as Radix } from "radix-ui";
import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import { focusWithoutKeyboard } from "../../lib/touchFocus";
import styles from "./Dialog.module.css";

export type DialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  /** Body: fields, explanation. */
  children?: ReactNode;
  /** Buttons, right-aligned; put the default action last. */
  actions: ReactNode;
};

/** Modal sheet in the centre of the screen with a title, body and action buttons. */
export function Dialog({ open, onOpenChange, title, description, children, actions }: DialogProps) {
  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className={styles.overlay} />
        <Radix.Content className={cx(styles.dialog, "sq")} onOpenAutoFocus={focusWithoutKeyboard}>
          <Radix.Title className={styles.title}>{title}</Radix.Title>
          {description ? (
            <Radix.Description className={styles.description}>{description}</Radix.Description>
          ) : (
            <Radix.Description className="sr-only">{title}</Radix.Description>
          )}
          {children && <div className={styles.body}>{children}</div>}
          <div className={styles.actions}>{actions}</div>
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
