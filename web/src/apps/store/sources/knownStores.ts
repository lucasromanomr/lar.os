// Well-known app stores of other home-server systems, listed on the Sources page for the user to
// add. None is added by LarOS on its own: each is run by other people, and its apps go through
// the usual install checks.
import type { MessageKey } from "@/i18n";

/** Layout of a store's archive, as the server reads it (`StoreSourceDto.kind`). */
export type StoreLayout = "casaos" | "umbrel" | "runtipi";

/** One store the Sources page offers, with what its detail sheet shows. */
export type KnownStore = {
  id: string;
  name: string;
  url: string;
  layout: StoreLayout;
  /** Who keeps the store (a person, team or company name; not translated). */
  maintainer: string;
  /** Rough size, as the store itself states it; `null` when it states none. */
  apps: string | null;
  /** The store's home page or repository. */
  website: string;
  /** One line for the list. */
  about: MessageKey;
  /** A paragraph for the detail sheet. */
  details: MessageKey;
  /** What to know before adding it; omitted when nothing stands out. */
  notes?: MessageKey;
};

export const KNOWN_STORES: readonly KnownStore[] = [
  {
    id: "bigbear", name: "Big Bear", layout: "casaos", maintainer: "BigBearTechWorld", apps: "200+",
    url: "https://github.com/bigbeartechworld/big-bear-casaos/archive/refs/heads/master.zip",
    website: "https://github.com/bigbeartechworld/big-bear-casaos",
    about: "apps.store.known.bigbear.about", details: "apps.store.known.bigbear.details",
  },
  {
    id: "linuxserver", name: "LinuxServer", layout: "casaos", maintainer: "WisdomSky", apps: "100+",
    url: "https://casaos-appstore.paodayag.dev/linuxserver.zip",
    website: "https://github.com/WisdomSky/CasaOS-LinuxServer-AppStore",
    about: "apps.store.known.linuxserver.about", details: "apps.store.known.linuxserver.details",
  },
  {
    id: "coolstore", name: "CoolStore", layout: "casaos", maintainer: "WisdomSky", apps: "60+",
    url: "https://paodayag.dev/coolstore/casaos/store.zip",
    website: "https://github.com/WisdomSky/CasaOS-Coolstore",
    about: "apps.store.known.coolstore.about", details: "apps.store.known.coolstore.details",
  },
  {
    id: "homeautomation", name: "Home Automation", layout: "casaos", maintainer: "mr-manuel", apps: null,
    url: "https://github.com/mr-manuel/CasaOS-HomeAutomation-AppStore/archive/refs/tags/latest.zip",
    website: "https://github.com/mr-manuel/CasaOS-HomeAutomation-AppStore",
    about: "apps.store.known.homeautomation.about", details: "apps.store.known.homeautomation.details",
  },
  {
    id: "runtipi", name: "Runtipi", layout: "runtipi", maintainer: "Runtipi", apps: null,
    url: "https://github.com/runtipi/runtipi-appstore/archive/refs/heads/master.zip",
    website: "https://github.com/runtipi/runtipi-appstore",
    about: "apps.store.known.runtipi.about", details: "apps.store.known.runtipi.details", notes: "apps.store.known.runtipi.notes",
  },
  {
    id: "umbrel", name: "umbrelOS", layout: "umbrel", maintainer: "Umbrel", apps: null,
    url: "https://github.com/getumbrel/umbrel-apps/archive/refs/heads/master.zip",
    website: "https://github.com/getumbrel/umbrel-apps",
    about: "apps.store.known.umbrel.about", details: "apps.store.known.umbrel.details", notes: "apps.store.known.umbrel.notes",
  },
];

/** Whether a known store is already among the sources (matched by address). */
export function isAdded(store: KnownStore, urls: readonly string[]): boolean {
  return urls.includes(store.url);
}

/** Sources by id. */
export function sourcesById<T extends { id: string }>(sources: readonly T[]): Map<string, T> {
  return new Map(sources.map((s) => [s.id, s]));
}
