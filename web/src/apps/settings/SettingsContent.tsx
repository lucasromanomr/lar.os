import { Suspense, useLayoutEffect, useRef } from "react";
import { LoadingView } from "@/design";
import { t } from "@/i18n";
import type { SettingsPage } from "./pages";
import type { Destination } from "./settingSearch";
import styles from "./Search.module.css";

/** Scope navigation to this window. Pages and their data may both load asynchronously. */
export function SettingsContent({ page, target }: { page: SettingsPage; target: Destination | null }) {
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const root = body.current;
    if (!root) return;
    const anchor = target?.anchor;
    if (!anchor) {
      root.parentElement?.scrollTo?.({ top: 0 });
      return;
    }
    const focus = () => {
      const section = root.querySelector<HTMLElement>(`[data-anchor="${anchor}"]`);
      if (!section) return false;
      section.tabIndex = -1;
      section.setAttribute("aria-label", t(anchor));
      section.focus({ preventScroll: true });
      section.scrollIntoView({ block: "nearest" });
      return true;
    };
    if (focus()) return;
    root.parentElement?.scrollTo?.({ top: 0 });
    const observer = new MutationObserver(() => { if (focus()) observer.disconnect(); });
    observer.observe(root, { childList: true, subtree: true });
    // Some sections only exist with matching hardware or an active integration.
    const timer = setTimeout(() => observer.disconnect(), 8000);
    return () => { clearTimeout(timer); observer.disconnect(); };
  }, [target]);
  return (
    <div ref={body} className={`enter ${styles.content}`}>
      <Suspense fallback={<LoadingView label={t("common.loading")} />}>
        <page.Component target={target} />
      </Suspense>
    </div>
  );
}
