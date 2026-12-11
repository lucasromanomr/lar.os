// The manifest of a page window, made on demand for `web:<appId>` ids.
import { Globe } from "@/design/icons";
import type { AppManifest } from "../types";
import { WebPage } from "./WebPage";
import { webTarget } from "./webWindows";

// One manifest per window, so its component keeps the same identity between renders.
const made = new Map<string, AppManifest>();

/** The manifest of page window `id`, or `undefined` when `id` is not an open page. */
export function webManifest(id: string): AppManifest | undefined {
  const target = webTarget(id);
  if (!target) return undefined;
  const known = made.get(id);
  if (known && known.title === target.name && known.iconSrc === target.icon) return known;
  const manifest: AppManifest = {
    id,
    titleKey: "webPage.title",
    title: target.name,
    icon: Globe,
    tone: "graphite",
    iconSrc: target.icon,
    window: { width: 1100, height: 720, minWidth: 420, minHeight: 300 },
    Component: () => <WebPage windowId={id} />,
  };
  made.set(id, manifest);
  return manifest;
}
