// Touch users choose when to raise the keyboard. Keep autofocus for mouse and keyboard users.

/** Whether the main pointer is a finger, so focusing a field would raise a keyboard. */
export function touchScreen(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(pointer: coarse)").matches;
}

/**
 * For Radix `onOpenAutoFocus`: on touch, focus the dialog itself instead of its first control,
 * so screen readers still land inside it and no keyboard comes up.
 */
export function focusWithoutKeyboard(event: Event): void {
  if (!touchScreen()) return;
  event.preventDefault();
  if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus({ preventScroll: true });
}
