import { useEffect, useRef, useState } from "react";
import { ApiError } from "@/api/client";
import { requestGuestApi, type FileRequestPreviewDto } from "@/api/fileRequests";
import { Button, EmptyState, ProgressBar, Spinner } from "@/design";
import { CloudOff, CloudUpload, Link2Off } from "@/design/icons";
import { t } from "@/i18n";
import { Logo } from "@/shell/common/Logo";
import { Wallpaper } from "@/shell/common/Wallpaper";
import { bytes, deadline, sendFailure } from "./options";
import styles from "./Requests.module.css";
import page from "../public/SharePage.module.css";

type Visit = "loading" | "closed" | "offline" | FileRequestPreviewDto;

/** A guest can only see their own selection. No account or folder lookup. */
export function RequestPage({ token }: { token: string }) {
  const [result, setResult] = useState<{ key: string; state: Visit }>();
  const [attempt, setAttempt] = useState(0);
  const key = `${token}:${attempt}`;
  const valid = /^[\w-]{43}$/.test(token);
  const visit = valid ? (result?.key === key ? result.state : "loading") : "closed";
  useEffect(() => {
    if (!valid) return;
    const controller = new AbortController();
    void requestGuestApi.preview(token, controller.signal).then(
      (info) => { if (!controller.signal.aborted) setResult({ key, state: info }); },
      (error) => {
        if (!controller.signal.aborted) setResult({ key, state: error instanceof ApiError && error.status === 404 ? "closed" : "offline" });
      },
    );
    return () => controller.abort();
  }, [token, valid, key]);

  return (
    <main className="centered-screen">
      <meta name="robots" content="noindex, nofollow" />
      <meta name="referrer" content="no-referrer" />
      <Wallpaper />
      <section className={`${page.card} material-thick sq`} aria-busy={visit === "loading"}>
        <header className={page.header}>
          <Logo size={40} />
          <span className={page.brand}>{t("fileRequests.brand")}</span>
        </header>
        {visit === "loading" && <Spinner label={t("common.loading")} />}
        {visit === "closed" && <EmptyState icon={Link2Off} title={t("fileRequests.closed")} />}
        {visit === "offline" && <EmptyState icon={CloudOff} title={t("share.public.generic")} actions={
          <Button onClick={() => setAttempt(attempt + 1)}>{t("common.retry")}</Button>
        } />}
        {typeof visit === "object" && <SendFiles token={token} limits={visit} />}
      </section>
    </main>
  );
}

type Transfer = { id: number; file: File; result?: string; failed?: boolean };

function SendFiles({ token, limits }: { token: string; limits: FileRequestPreviewDto }) {
  const nextId = useRef(0);
  const picker = useRef<HTMLInputElement>(null);
  const sending = useRef<AbortController | null>(null);
  const [queue, setQueue] = useState<Transfer[]>([]);
  const [current, setCurrent] = useState<number | null>(null);
  const pending = current !== null;
  const finished = queue.length > 0 && queue.every((entry) => entry.result !== undefined);
  useEffect(() => () => sending.current?.abort(), []);

  const send = async () => {
    if (sending.current) return;
    const controller = new AbortController();
    sending.current = controller;
    for (const [i, entry] of queue.entries()) {
      if (entry.result) continue;
      setCurrent(i);
      let result = t("fileRequests.sent");
      let failed = false;
      try {
        await requestGuestApi.send(token, entry.file, controller.signal);
      } catch (failure) {
        if (controller.signal.aborted) return;
        result = sendFailure(failure);
        failed = true;
      }
      if (controller.signal.aborted) return;
      setQueue((list) => list.map((item, index) => index === i ? { ...item, result, failed } : item));
    }
    setCurrent(null);
    sending.current = null;
  };

  return (
    <div className={styles.form}>
      <h1 className={page.title}><CloudUpload aria-hidden="true" />{t("fileRequests.sendTitle")}</h1>
      <p>{t("fileRequests.guestHint", { size: bytes(limits.perFile) })}</p>
      <p className={styles.hint}>{t("fileRequests.deadline", { when: deadline(limits.expiresAt) })}</p>
      <input ref={picker} hidden type="file" multiple aria-label={t("fileRequests.choose")} onChange={(event) => {
        const files = Array.from(event.currentTarget.files ?? []);
        if (files.length) setQueue(files.map((file) => file.size === 0 || file.size > limits.perFile
          ? { id: nextId.current++, file, result: t("fileRequests.size", { size: bytes(limits.perFile) }), failed: true } : { id: nextId.current++, file }));
        event.currentTarget.value = "";
      }} />
      <div className={styles.line}>
        <Button variant={!queue.length || finished ? "primary" : "secondary"} disabled={pending}
          onClick={() => picker.current?.click()}>{t("fileRequests.choose")}</Button>
        {queue.length > 0 && !finished &&
          <Button variant="primary" disabled={pending} onClick={() => void send()}>{t("fileRequests.send")}</Button>}
      </div>
      {pending && <ProgressBar percent={queue.length > 1 ? current * 100 / queue.length : null}
        kind="accent" label={t("fileRequests.sending")} />}
      <ul className={styles.field} aria-live="polite">
        {queue.map(({ id, file, result, failed }, i) => (
          <li key={id} className={styles.line}>
            <span className={styles.filename}>{file.name}</span>
            <span className={failed ? styles.error : styles.hint}>
              {result ?? (i === current ? t("fileRequests.sending") : bytes(file.size))}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
