import { useState } from "react";
import { AppIcon } from "@/design";
import { appGlyph } from "./logic";

/** The app's logo from the catalog, or its category glyph when there is none or it fails to load. */
export function StoreAppIcon({ src, category, size }: { src: string | null; category?: string; size: number }) {
  const [broken, setBroken] = useState(false);
  const glyph = appGlyph(category);
  if (!src || broken) return <AppIcon icon={glyph.icon} tone={glyph.tone} size={size} />;
  return (
    <>
      <AppIcon icon={glyph.icon} tone={glyph.tone} size={size} src={src} />
      {/* Probe the same URL to learn whether it loads; AppIcon's img has no error hook. */}
      <img src={src} alt="" hidden onError={() => setBroken(true)} />
    </>
  );
}
