import styles from "./copyText.module.css";

/** Copies text on HTTPS and on local HTTP, restoring focus after the fallback. */
export async function copyText(text: string, container: HTMLElement): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // The Clipboard API needs HTTPS. LarOS also runs on local HTTP.
    const active = document.activeElement;
    const field = document.createElement("textarea");
    field.className = styles.clipboard ?? "";
    field.value = text;
    field.readOnly = true;
    container.append(field);
    field.select();
    try {
      return document.execCommand("copy");
    } catch {
      return false;
    } finally {
      field.remove();
      if (active instanceof HTMLElement) active.focus({ preventScroll: true });
    }
  }
}
