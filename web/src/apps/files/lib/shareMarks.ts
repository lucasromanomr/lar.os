import type { ShareDto } from "@/api/generated/ShareDto";
import type { ShareLinkDto } from "@/api/generated/ShareLinkDto";

/** How one file or folder is shared: as a network (SMB) share and/or by public links. */
export type ShareMark = { network: ShareDto | null; links: number };

/** Marks by path, from the network shares and the share links; expired or used-up links don't count. */
export function buildMarks(shares: readonly ShareDto[], links: readonly ShareLinkDto[]): ReadonlyMap<string, ShareMark> {
  const marks = new Map<string, ShareMark>();
  const at = (path: string) => {
    const mark = marks.get(path) ?? { network: null, links: 0 };
    marks.set(path, mark);
    return mark;
  };
  for (const share of shares) at(share.path).network = share;
  for (const link of links) if (link.active) at(link.path).links += 1;
  return marks;
}
