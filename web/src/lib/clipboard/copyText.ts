import styles from "./copyText.module.css";

/**
 * Puts `text` on the system clipboard and says whether it worked.
 *
 * The Clipboard API exists only on secure pages (HTTPS or localhost), and LarOS is often
 * opened over plain HTTP on the local network, where `navigator.clipboard` is missing or
 * refuses. Then the text goes through a hidden field and the older copy command. That
 * field is placed next to `near` (the button pressed) rather than at the end of the page,
 * so a dialog's focus trap does not pull the focus back before the copy runs.
 */
export async function copyText(text: string, near?: Element | null): Promise<boolean> {
  try {
    if (navigator.clipboard) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Refused (not a secure page, no permission): try the hidden field below.
  }
  return copyThroughField(text, near?.parentElement ?? document.body);
}

function copyThroughField(text: string, host: Element): boolean {
  const active = document.activeElement;
  const field = document.createElement("textarea");
  field.className = styles.field ?? "";
  field.value = text;
  field.readOnly = true;
  field.setAttribute("aria-hidden", "true");
  host.append(field);
  field.select();
  field.setSelectionRange(0, text.length);
  try {
    return document.execCommand("copy");
  } catch {
    return false;
  } finally {
    field.remove();
    if (active instanceof HTMLElement) active.focus({ preventScroll: true });
  }
}
