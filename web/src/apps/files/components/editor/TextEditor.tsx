import { Dialog } from "radix-ui";
import { useEffect, useState } from "react";
import { Download, TextWrap, X } from "@/design/icons";
import { Button, IconButton, Spinner } from "@/design";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { useCodeMirror } from "../../hooks/useCodeMirror";
import { useTextFile } from "../../hooks/useTextFile";
import { editorLanguage, LANGUAGE_NAMES } from "../../lib/editorLanguage";
import { errorText } from "../../lib/messages";
import { ApiError } from "@/api/client";
import { focusContent } from "../media/focusContent";
import { ConflictDialog, UnsavedDialog } from "./EditorDialogs";
import viewer from "../media/Viewer.module.css";
import styles from "./Editor.module.css";

export type TextEditorProps = { entry: FileEntry; onClose: () => void; onDownload: () => void; onSaved?: () => void };

/**
 * Full-window editor for text and code: highlighting by file name, ⌘S/Ctrl+S saves, closing
 * with changes asks first, and a file changed elsewhere is never overwritten silently.
 */
export function TextEditor({ entry, onClose, onDownload, onSaved }: TextEditorProps) {
  const file = useTextFile(entry);
  const language = editorLanguage(entry.name);
  const [wrap, setWrap] = useState(false);
  const [asking, setAsking] = useState(false);
  const { host, editor } = useCodeMirror(file.state.status === "ready" ? file.state.text : null, language, {
    onChange: file.changed,
    onSave: () => void save(),
  });
  const save = async (overwrite = false) => {
    const ok = await file.save(editor?.text() ?? "", overwrite);
    if (ok) onSaved?.();
    return ok;
  };
  const close = () => (file.dirty ? setAsking(true) : onClose());
  // Back to the text once a question closes; after Radix's own focus return, which waits a tick.
  const asked = asking || file.conflict;
  useEffect(() => {
    if (asked || !editor) return;
    const timer = setTimeout(() => editor.focus(), 0);
    return () => clearTimeout(timer);
  }, [asked, editor]);
  const toggleWrap = () => {
    setWrap(!wrap);
    editor?.setWrap(!wrap);
  };
  const status = file.saving ? t("files.editor.saving") : file.dirty ? t("files.editor.edited") : language ? LANGUAGE_NAMES[language] : t("files.editor.plainText");

  return (
    <Dialog.Root open onOpenChange={(open) => !open && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className={`${viewer.overlay} ${styles.overlay}`} />
        <Dialog.Content className={`${viewer.content} ${styles.content}`} onOpenAutoFocus={focusContent} aria-describedby={undefined}>
          <header className={viewer.bar}>
            <IconButton label={t("files.preview.close")} onClick={close}><X aria-hidden="true" /></IconButton>
            <div className={viewer.titles}>
              <Dialog.Title className={`${viewer.title} truncate`}>{entry.name}</Dialog.Title>
              <p className={viewer.position} aria-live="polite">{status}</p>
            </div>
            <IconButton label={t("files.editor.wrap")} pressed={wrap} onClick={toggleWrap}><TextWrap aria-hidden="true" /></IconButton>
            <IconButton label={t("files.download")} onClick={onDownload}><Download aria-hidden="true" /></IconButton>
            <Button variant="primary" disabled={!file.dirty || file.saving} onClick={() => void save()}>{t("files.editor.save")}</Button>
          </header>
          {file.error !== null && <p role="alert" className={styles.error}>{errorText(file.error)}</p>}
          <EditorBody file={file} host={host} onDownload={onDownload} />
        </Dialog.Content>
      </Dialog.Portal>
      {asking && <UnsavedDialog name={entry.name} onCancel={() => setAsking(false)} onDiscard={onClose}
        onSave={() => void save().then((ok) => (ok ? onClose() : setAsking(false)))} />}
      {file.conflict && <ConflictDialog name={entry.name} onCancel={file.dismissConflict}
        onReload={() => { file.dismissConflict(); file.reload(); }} onKeepMine={() => void save(true)} />}
    </Dialog.Root>
  );
}

type BodyProps = { file: ReturnType<typeof useTextFile>; host: React.RefObject<HTMLDivElement | null>; onDownload: () => void };

/** The editor area, or why the file cannot be edited here. */
function EditorBody({ file, host, onDownload }: BodyProps) {
  if (file.state.status === "failed") {
    const reason = errorText(new ApiError(0, file.state.code, ""));
    return (
      <div className={styles.message} role="alert">
        <p>{reason}</p>
        <Button onClick={onDownload}>{t("files.download")}</Button>
      </div>
    );
  }
  return (
    <div className={styles.paper}>
      {file.state.status === "loading" && <div className={styles.message}><Spinner label={t("common.loading")} /></div>}
      <div ref={host} className={styles.host} />
    </div>
  );
}
