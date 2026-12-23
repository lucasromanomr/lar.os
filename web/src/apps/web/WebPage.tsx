import { useEffect, useState, useSyncExternalStore } from "react";
import { Button, EmptyState, IconButton, LinkButton, Spinner } from "@/design";
import { AppWindow, ExternalLink, RotateCw } from "@/design/icons";
import { t } from "@/i18n";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { useAddressBar } from "./addressBar";
import { matchingApp, openBrowserWindow, webAddress } from "./destinations";
import { mixedContent } from "./framing";
import { knownSource, pageSource, retryPageSource, type PageSource } from "./pageSource";
import { openInTab, subscribeWindows, webTarget, type WebTarget } from "./webWindows";
import styles from "./WebPage.module.css";

const APP_SANDBOX = [
  "allow-same-origin", "allow-scripts", "allow-forms", "allow-modals", "allow-popups",
  "allow-popups-to-escape-sandbox", "allow-downloads", "allow-pointer-lock",
  "allow-presentation", "allow-top-navigation-by-user-activation",
].join(" ");

// Arbitrary websites do not get installed apps' cookie, clipboard or parent navigation privileges.
const LINK_SANDBOX = "allow-scripts allow-forms allow-downloads";

type Props = { target: WebTarget; url: URL; appId: string | undefined };

function PageContent({ target, url, appId }: Props) {
  const [source, setSource] = useState<PageSource | undefined>(() => {
    if (url.origin === location.origin) return { kind: "tab" };
    if (appId) return knownSource(appId, target.url, undefined, target.publicFrame);
    return mixedContent(url.href) ? { kind: "tab" } : { kind: "frame", src: url.href };
  });
  useEffect(() => {
    if (!appId || url.origin === location.origin) return;
    let live = true;
    void pageSource(appId, target.url, undefined, location, target.publicFrame).then((answer) => { if (live) setSource(answer); });
    return () => { live = false; };
  }, [appId, target.url, target.publicFrame, url.origin]);

  if (!source) return <div className={styles.center}><Spinner label={t("webPage.loading")} /></div>;
  if (source.kind === "tab") {
    return (
      <div className={styles.center}>
        <EmptyState icon={ExternalLink} title={t("webPage.blocked", { name: target.name })}
          description={t("webPage.blockedHint")}
          actions={<LinkButton href={url.href} target="_blank" rel="noopener noreferrer">{t("webPage.openInTab")}</LinkButton>} />
      </div>
    );
  }
  return (
    <iframe className={styles.frame} title={target.name} src={source.src} referrerPolicy="no-referrer"
      allow={appId ? "fullscreen; clipboard-read; clipboard-write; autoplay; picture-in-picture" : "fullscreen; picture-in-picture"}
      sandbox={appId ? APP_SANDBOX : LINK_SANDBOX} />
  );
}

/** Frame refusal, login failures and cookie errors are opaque to the embedding page.
 * Offer external navigation even when a browser reports a successful iframe load. */
export function WebPage({ windowId }: { windowId: string }) {
  const target = useSyncExternalStore(subscribeWindows, () => webTarget(windowId));
  const barVisible = useAddressBar(windowId);
  const overview = useAppsOverview();
  const [attempt, setAttempt] = useState(0);
  const url = target && webAddress(target.url);
  if (!target || !url) return null;
  const localApps = overview.failed || overview.data?.throughTunnel ? [] : overview.data?.apps ?? [];
  const appId = target.appId ?? matchingApp(url, localApps) ?? undefined;
  // Wait for the first local inventory instead of loading a shortcut twice, once without the listener.
  const pending = !target.appId && !overview.data && overview.refreshing && url.protocol === "http:" &&
    url.hostname === location.hostname && url.origin !== location.origin;
  const reload = () => {
    if (appId) retryPageSource(appId);
    setAttempt((n) => n + 1);
  };
  return (
    <div className={styles.page} data-bar={barVisible}>
      <div className={styles.bar} inert={!barVisible} aria-hidden={!barVisible} role="group" aria-label={t("webPage.controls")}>
        <IconButton variant="ghost" size="sm" label={t("webPage.reload")} onClick={reload}><RotateCw aria-hidden="true" /></IconButton>
        <bdi className={styles.host} title={url.host}>{url.host}</bdi>
        <Button size="sm" icon={<AppWindow aria-hidden="true" />} aria-label={t("webPage.openInBrowser")}
          onClick={() => openBrowserWindow(target.url)}>{t("webPage.browser")}</Button>
        <IconButton size="sm" variant="ghost" label={t("webPage.openInTab")} onClick={() => openInTab(target.url)}>
          <ExternalLink aria-hidden="true" />
        </IconButton>
      </div>
      {pending ? <div className={styles.center}><Spinner label={t("webPage.loading")} /></div>
        : <PageContent key={JSON.stringify([appId, target.url, target.publicFrame, attempt])} appId={appId} target={target} url={url} />}
    </div>
  );
}
