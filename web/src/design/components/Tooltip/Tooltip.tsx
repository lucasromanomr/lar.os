import { Tooltip as Radix } from "radix-ui";
import type { ReactElement, ReactNode } from "react";
import styles from "./Tooltip.module.css";

export type TooltipProps = {
  /** What the bubble says. Keep it to a few words; it is a hint, never the only label. */
  content: ReactNode;
  /** One focusable element (a button). It keeps its own accessible name. */
  children: ReactElement;
  side?: "top" | "bottom" | "left" | "right";
};

/**
 * A small dark bubble shown after a short hover or on keyboard focus, never on touch.
 * Each tooltip brings its own provider, so no app needs to mount one.
 */
export function Tooltip({ content, children, side = "bottom" }: TooltipProps) {
  return (
    <Radix.Provider delayDuration={500} skipDelayDuration={300}>
      <Radix.Root>
        <Radix.Trigger asChild>{children}</Radix.Trigger>
        <Radix.Portal>
          <Radix.Content side={side} sideOffset={6} collisionPadding={8} className={styles.tip}>
            {content}
          </Radix.Content>
        </Radix.Portal>
      </Radix.Root>
    </Radix.Provider>
  );
}
