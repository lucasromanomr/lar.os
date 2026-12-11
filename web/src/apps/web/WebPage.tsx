// The body of a page window: the installed app's own page in a frame.
import { useEffect, useState } from "react";
import type { AppFramingDto } from "@/api/generated/AppFramingDto";
import { Button, EmptyState, Spinner } from "@/design";
import { ExternalLink } from "@/design/icons";
import { t } from "@/i18n";
import { checkFraming, knownFraming, openInTab, webTarget } from "./webWindows";
import styles from "./WebPage.module.css";

type Props = { windowId: string };

const SANDBOX = [
  "allow-same-origin",
  "allow-scripts",
  "allow-forms",
  "allow-modals",
  "allow-popups",
  "allow-popups-to-escape-sandbox",
  "allow-downloads",
  "allow-pointer-lock",
  "allow-presentation",
  "allow-top-navigation-by-user-activation",
].join(" ");

/**
 * The app's page in an iframe once the server says it may be framed. A page that refuses
 * frames gets a short note and a button that opens it in a new tab.
 */
export function WebPage({ windowId }: Props) {
  const target = webTarget(windowId);
  const appId = target?.appId ?? "";
  const [framing, setFraming] = useState<AppFramingDto | undefined>(() => knownFraming(appId));
  useEffect(() => {
    let live = true;
    if (appId) void checkFraming(appId).then((answer) => live && setFraming(answer));
    return () => {
      live = false;
    };
  }, [appId]);

  if (!target) return null;
  if (framing === undefined) {
    return (
      <div className={styles.center}>
        <Spinner label={t("webPage.loading")} />
      </div>
    );
  }
  if (framing === "blocked" || framing === "noPage") {
    return (
      <div className={styles.center}>
        <EmptyState
          icon={ExternalLink}
          title={t("webPage.blocked", { name: target.name })}
          description={t("webPage.blockedHint")}
          actions={<Button onClick={() => openInTab(target.url)}>{t("webPage.openInTab")}</Button>}
        />
      </div>
    );
  }
  return (
    <iframe
      className={styles.frame}
      src={target.url}
      title={target.name}
      allow="fullscreen; clipboard-read; clipboard-write; autoplay; picture-in-picture"
      referrerPolicy="no-referrer"
      // The app keeps its own origin and features, but can't navigate LarOS away without a click.
      sandbox={SANDBOX}
    />
  );
}
