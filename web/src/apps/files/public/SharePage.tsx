import { CloudOff, Link2Off, Lock } from "@/design/icons";
import type { ReactNode } from "react";
import { Button, EmptyState, Spinner } from "@/design";
import { t } from "@/i18n";
import { Logo } from "@/shell/common/Logo";
import { Wallpaper } from "@/shell/common/Wallpaper";
import { SharedFile } from "./SharedFile";
import { SharedFolder } from "./SharedFolder";
import { UnlockForm } from "./UnlockForm";
import { type SharedState, useSharedItem } from "./useSharedItem";
import { expiresText } from "./expiresText";
import styles from "./SharePage.module.css";

export type SharePageProps = { token: string };

/** The page a visitor without an account sees at `/s/<token>`. */
export function SharePage({ token }: SharePageProps) {
  const { state, reload } = useSharedItem(token);
  return (
    <main className="centered-screen">
      {/* The SPA fallback serves this page without X-Robots-Tag; React hoists this into <head>. */}
      <meta name="robots" content="noindex, nofollow" />
      <Wallpaper />
      <section className={`${styles.card} material-thick sq`} aria-busy={state.kind === "loading"}>
        <header className={styles.header}>
          <Logo size={40} />
          <span className={styles.brand}>{t("share.public.brand")}</span>
        </header>
        <Content token={token} state={state} reload={reload} />
      </section>
    </main>
  );
}

function Content({ token, state, reload }: { token: string; state: SharedState; reload: () => void }): ReactNode {
  switch (state.kind) {
    case "loading":
      return <div className={styles.center}><Spinner label={t("common.loading")} /></div>;
    case "missing":
      return <EmptyState icon={Link2Off} title={t("share.public.missing")} description={t("share.public.missingHint")} />;
    case "failed":
      return <EmptyState icon={CloudOff} title={t("share.public.generic")} actions={<Button onClick={reload}>{t("common.retry")}</Button>} />;
    case "locked":
      return (
        <>
          <Title icon={<Lock aria-hidden="true" />} text={t("share.public.lockedTitle")} expiresAt={state.expiresAt} />
          <UnlockForm token={token} onUnlocked={reload} />
        </>
      );
    case "ready":
      return (
        <>
          <Title text={state.item.name} expiresAt={state.expiresAt} />
          {state.item.isFolder ? <SharedFolder token={token} name={state.item.name} onGone={reload} /> : <SharedFile token={token} item={state.item} />}
        </>
      );
  }
}

function Title({ icon, text, expiresAt }: { icon?: ReactNode; text: string; expiresAt: string | null }) {
  return (
    <div className={styles.titleBlock}>
      <h1 className={styles.title}>{icon}<span className="truncate">{text}</span></h1>
      {expiresAt && <p className={styles.expires}>{expiresText(expiresAt)}</p>}
    </div>
  );
}
