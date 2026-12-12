/** Only these reviewed projects can offer a walkthrough in the directory. */
const guides = {
  "immich-app/immich": { id: "phone", docs: "https://docs.immich.app/features/mobile-backup/", client: "https://immich.app/download" },
  "syncthing/syncthing": { id: "sync", docs: "https://docs.syncthing.net/intro/getting-started.html", client: "https://syncthing.net/downloads/" },
  "photoprism/photoprism": { id: "albums", docs: "https://docs.photoprism.app/user-guide/organize/moments/", client: "https://docs.photoprism.app/user-guide/search/filters/" },
} as const;

export type Guide = typeof guides[keyof typeof guides];

/** Identify the editorial project's guide by its canonical repository. */
export function guideFor(repo: string): Guide | undefined {
  return Object.hasOwn(guides, repo) ? guides[repo as keyof typeof guides] : undefined;
}

/** Never put paths, credentials, fragments or parameters in a pairing QR code. */
export function pairingOrigin(address: string | null) {
  if (!address) return null;
  try {
    const url = new URL(address);
    return ["https:", "http:"].includes(url.protocol) && !url.username && !url.password &&
      url.pathname === "/" && !url.search && !url.hash ? url.origin : null;
  } catch {
    return null;
  }
}

const day = (d: Date) => d.toISOString().slice(0, 10);
function parseDay(value: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return null;
  const d = new Date(value);
  return Number.isFinite(d.getTime()) && day(d) === value ? d : null;
}

/** PhotoPrism's before filter excludes the upper bound. Count calendar days in UTC. */
export function albumQuery(from: string, until: string, label: string) {
  const end = parseDay(until);
  if (!end || !parseDay(from) || from > until || until === "9999-12-31") return null;
  const name = label.trim();
  if (name && !/^[\p{L}\p{N}\p{M} _-]{1,64}$/u.test(name)) return null;
  end.setUTCDate(end.getUTCDate() + 1);
  const dates = 'after:"' + from + '" before:"' + day(end) + '"';
  return name ? dates + ' label:"' + name + '"' : dates;
}
