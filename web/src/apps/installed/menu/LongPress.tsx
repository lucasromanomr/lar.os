import { type CSSProperties, type HTMLAttributes, type KeyboardEvent, type PointerEvent, type Ref, useRef, useState } from "react";
import styles from "./AppMenu.module.css";

/** How long a finger rests on an item before its menu opens, and how far it may drift meanwhile. */
const HOLD_MS = 500;
const SLOP_PX = 8;

type Props = HTMLAttributes<HTMLDivElement> & {
  ref?: Ref<HTMLDivElement>;
  /** Position in its list, for the staggered entrance. */
  index: number;
};

/** Opens the context menu around `target` as a right-click at (x, y) would. */
function openMenuAt(target: EventTarget, x: number, y: number): void {
  target.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: x, clientY: y }));
}

/**
 * The trigger of an app's context menu. Besides right-click it opens the menu after a 500 ms
 * touch hold (the item shrinks a little while held, like a press on iOS) and from the keyboard
 * with Shift+F10 or the Menu key. It takes no room of its own (`display: contents`).
 */
export function LongPress({ ref, index, style, children, onPointerDown, onPointerMove, onPointerUp, onPointerCancel, onKeyDown, ...rest }: Props) {
  const [pressing, setPressing] = useState(false);
  const hold = useRef<{ timer: ReturnType<typeof setTimeout>; x: number; y: number } | null>(null);
  const fired = useRef(false);
  const cancel = () => {
    if (hold.current) clearTimeout(hold.current.timer);
    hold.current = null;
    setPressing(false);
  };

  const down = (event: PointerEvent<HTMLDivElement>) => {
    onPointerDown?.(event);
    if (event.pointerType === "mouse" || event.button !== 0) return;
    const { target, clientX: x, clientY: y } = event;
    fired.current = false;
    setPressing(true);
    const timer = setTimeout(() => {
      cancel();
      fired.current = true;
      navigator.vibrate?.(10);
      openMenuAt(target, x, y);
    }, HOLD_MS);
    hold.current = { timer, x, y };
  };
  const move = (event: PointerEvent<HTMLDivElement>) => {
    onPointerMove?.(event);
    const start = hold.current;
    if (start && Math.hypot(event.clientX - start.x, event.clientY - start.y) > SLOP_PX) cancel();
  };
  const key = (event: KeyboardEvent<HTMLDivElement>) => {
    onKeyDown?.(event);
    if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;
    event.preventDefault();
    const box = (event.target as HTMLElement).getBoundingClientRect();
    openMenuAt(event.target, box.left + Math.min(24, box.width / 2), box.top + box.height / 2);
  };

  return (
    <div
      ref={ref}
      role="presentation"
      className={styles.press}
      data-pressing={pressing || undefined}
      {...rest}
      style={{ ...style, "--i": index } as CSSProperties}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={(event) => (onPointerUp?.(event), cancel())}
      onPointerCancel={(event) => (onPointerCancel?.(event), cancel())}
      onKeyDown={key}
      // The finger lifting after a hold must not also select the item.
      onClickCapture={(event) => {
        if (!fired.current) return;
        fired.current = false;
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      {children}
    </div>
  );
}
