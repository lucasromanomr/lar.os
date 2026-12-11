// The body of a page window: the installed app's own page in a frame.
import { useEffect, useState } from "react";
import { Button, EmptyState, Spinner } from "@/design";
import { ExternalLink } from "@/design/icons";
import { t } from "@/i18n";
import { knownSource, pageSource, type PageSource } from "./pageSource";
import { openInTab, webTarget } from "./webWindows";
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
 * The app's page in an iframe, from LarOS's frame listener or the app's own address. A page
 * no window can show gets a short note and a button that opens it in a new tab.
 */
export function WebPage({ windowId }: Props) {
  const target = webTarget(windowId);
  const appId = target?.appId ?? "";
  const url = target?.url ?? "";
  const [source, setSource] = useState<PageSource | undefined>(() => knownSource(appId));
  useEffect(() => {
    let live = true;
    if (appId) void pageSource(appId, url).then((answer) => live && setSource(answer));
    return () => {
      live = false;
    };
  }, [appId, url]);

  if (!target) return null;
  if (source === undefined) {
    return (
      <div className={styles.center}>
        <Spinner label={t("webPage.loading")} />
      </div>
    );
  }
  if (source.kind === "tab") {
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
      src={source.src}
      title={target.name}
      allow="fullscreen; clipboard-read; clipboard-write; autoplay; picture-in-picture"
      referrerPolicy="no-referrer"
      // The app keeps its own origin and features, but can't navigate LarOS away without a click.
      sandbox={SANDBOX}
    />
  );
}
