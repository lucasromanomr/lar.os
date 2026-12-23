import { Dialog as Radix } from "radix-ui";
import { type ReactNode, type RefObject, useLayoutEffect, useRef } from "react";
import { cx } from "../../lib/cx";
import { focusWithoutKeyboard } from "../../lib/touchFocus";
import styles from "./Dialog.module.css";

export type DialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  /** Focus the title when a multi-step dialog changes its heading. */
  focusTitle?: boolean;
  description?: string;
  /** Focus target when a dialog is opened from a menu outside the dialog. */
  returnFocus?: RefObject<HTMLElement | null>;
  /** Body: fields, explanation. */
  children?: ReactNode;
  /** Buttons, right-aligned; put the default action last. */
  actions: ReactNode;
};

/** Modal sheet in the centre of the screen with a title, body and action buttons. */
export function Dialog({ open, onOpenChange, title, focusTitle, description, returnFocus, children, actions }: DialogProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    if (open && focusTitle && title) heading.current?.focus();
  }, [open, focusTitle, title]);

  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className={styles.overlay} />
        <Radix.Content className={cx(styles.dialog, "sq")} onOpenAutoFocus={(event) => {
          if (!focusTitle) return focusWithoutKeyboard(event);
          event.preventDefault();
          heading.current?.focus();
        }} onCloseAutoFocus={(event) => {
          if (!returnFocus?.current) return;
          event.preventDefault();
          returnFocus.current.focus();
        }}>
          <Radix.Title className={styles.title} ref={heading} tabIndex={focusTitle ? -1 : undefined}>{title}</Radix.Title>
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
