// Focusing a text field on a touch screen raises the virtual keyboard. On Android the page is
// laid out above it, so a dialog that grabs a field on open shrinks the whole page (on a
// foldable or tablet that used to flip the desktop to the phone layout). On touch, dialogs and
// fields therefore wait for a tap before taking focus; mouse and keyboard users keep autofocus.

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
