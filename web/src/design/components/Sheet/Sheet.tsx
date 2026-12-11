import { Dialog as Radix } from "radix-ui";
import { type ReactNode, useState } from "react";
import { X } from "../../icons";
import { cx } from "../../lib/cx";
import { focusWithoutKeyboard } from "../../lib/touchFocus";
import { IconButton } from "../IconButton/IconButton";
import { SheetContext } from "./context";
import { SheetNav, type SheetNavProps } from "./SheetNav";
import styles from "./Sheet.module.css";

export type SheetProps<T extends string = string> = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Restores the opener when the sheet is controlled outside its subtree. */
  onCloseAutoFocus?: (event: Event) => void;
  title: string;
  description?: string;
  /** Name of the close button in the header. */
  closeLabel: string;
  /** md: about 720 px wide, grows with its content; lg: up to 960 px wide and 85% of the height. */
  size?: "md" | "lg";
  /** Sections: a column on the left on wide screens, a strip under the title on phones. */
  nav?: SheetNavProps<T>;
  /** Things beside the title, such as a status badge. */
  accessory?: ReactNode;
  children: ReactNode;
};

/**
 * A large modal sheet for forms that need room: a fixed header, a body that scrolls, an optional
 * section list and a footer that stays at the bottom (filled by `SheetFooter`). Centred on wide
 * screens, nearly full width on tablets and full screen, inside the safe areas, on phones.
 */
export function Sheet<T extends string>({ open, onOpenChange, onCloseAutoFocus, title, description, closeLabel, size = "md", nav, accessory, children }: SheetProps<T>) {
  const [footer, setFooter] = useState<HTMLDivElement | null>(null);
  const close = () => onOpenChange(false);
  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className={styles.overlay} />
        <Radix.Content className={cx(styles.sheet, styles[size], nav && styles.withNav, "sq")} onOpenAutoFocus={focusWithoutKeyboard} onCloseAutoFocus={onCloseAutoFocus}>
          <header className={styles.header}>
            <div className={styles.heading}>
              <Radix.Title className={styles.title}>{title}</Radix.Title>
              {description ? (
                <Radix.Description className={styles.description}>{description}</Radix.Description>
              ) : (
                <Radix.Description className="sr-only">{title}</Radix.Description>
              )}
            </div>
            {accessory}
            <IconButton label={closeLabel} size="sm" onClick={close}>
              <X aria-hidden="true" />
            </IconButton>
          </header>
          {nav && <SheetNav {...nav} />}
          <SheetContext.Provider value={{ footer, close }}>
            <div className={styles.body}>{children}</div>
          </SheetContext.Provider>
          <div ref={setFooter} className={styles.footer} />
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
