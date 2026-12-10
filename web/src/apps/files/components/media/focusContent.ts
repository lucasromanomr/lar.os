/**
 * `onOpenAutoFocus` for the viewers: focus the viewer itself instead of its first button. Focus
 * on the Close button would open its tooltip, and the first Escape would only close the tooltip.
 */
export function focusContent(event: Event): void {
  event.preventDefault();
  if (event.target instanceof HTMLElement) event.target.focus({ preventScroll: true });
}
