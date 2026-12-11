import { Globe } from "@/design/icons";
import type { Link } from "@/api/links";
import { AppIcon } from "@/design";
import { linkIconSrc, toneFor } from "./linkVisual";

/**
 * A link tile's picture: the site's icon or the chosen image on a white tile, or a coloured
 * globe for a plain tile (and whenever the picture can't be fetched).
 */
export function LinkPicture({ link, size }: { link: Link; size: number | string }) {
  return <AppIcon icon={Globe} tone={toneFor(link.url)} size={size} src={linkIconSrc(link)} />;
}
