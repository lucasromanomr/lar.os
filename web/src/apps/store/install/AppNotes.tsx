import { Check, Copy } from "@/design/icons";
import { Fragment, useId, useState } from "react";
import type { LocalizedTextDto } from "@/api/appJobs";
import { Button } from "@/design";
import { locale, t } from "@/i18n";
import { noteParts, pickText, plainNotes } from "./notes";
import styles from "./Notes.module.css";

type Props = { notes: LocalizedTextDto };

/**
 * The catalog's sign-in details and first steps for an app, as plain text with the values to copy in inline
 * code, and a button that copies the whole text. Shown before installing and with the installed app's settings.
 */
export function AppNotes({ notes }: Props) {
  const headingId = useId();
  const [copy, setCopy] = useState<"idle" | "copied" | "failed">("idle");
  const text = pickText(notes, locale);
  const onCopy = async () => {
    try {
      await navigator.clipboard.writeText(plainNotes(text));
      setCopy("copied");
    } catch {
      // No clipboard over plain HTTP on some browsers: the text stays selectable by hand.
      setCopy("failed");
    }
  };
  return (
    <section className={styles.notes} aria-labelledby={headingId}>
      <div className={styles.header}>
        <h3 id={headingId} className={styles.title}>
          {t("apps.notes.title")}
        </h3>
        <Button size="sm" icon={copy === "copied" ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={() => void onCopy()}>
          {copy === "copied" ? t("apps.notes.copied") : t("apps.notes.copy")}
        </Button>
      </div>
      <p className={styles.text}>
        {noteParts(text).map((part) => (part.code ? <code key={part.at}>{part.text}</code> : <Fragment key={part.at}>{part.text}</Fragment>))}
      </p>
      {copy === "failed" && (
        <p className={styles.failed} role="alert">
          {t("apps.notes.copyFailed")}
        </p>
      )}
    </section>
  );
}
