# Credits

LarOS is a new project, written from scratch in Rust. It draws on ideas and features from two projects, which we thank:

- **[CasaOS](https://github.com/IceWhaleTech/CasaOS)** and **ZimaOS**, by IceWhale Technology: the idea of a personal cloud system with a Docker app store. CasaOS is Apache-2.0; if any part of it is reused, it comes with its original copyright notice and license, and is listed here.
- **[Home io](https://github.com/doctor-io/homeio)**, by doctor-io: the in-browser desktop experience, the way features are organised and many of the functions LarOS intends to offer. Home io is AGPL-3.0, so **none of its code, styles, text or translations is copied** here: it serves only as a behavioural reference (see `docs/adr/0002-clean-room-rewrite.md`).

Optional catalog formats

- **[umbrelOS](https://github.com/getumbrel/umbrel-apps)** publishes the YAML manifest catalog.
- **[Runtipi](https://github.com/runtipi/runtipi-appstore)** publishes the JSON catalog.

LarOS reads these archives only when a user adds the corresponding source. The format readers are independently written.

Third-party material included in this repository:

| What | Source | License |
|---|---|---|
| `.claude/skills/*` | see `.claude/skills/README.md` | MIT, BSD-3-Clause, CC BY-SA 4.0 |
| `.agents/skills/vercel-react-native-skills/` | [Vercel React Native Skills](https://github.com/vercel-labs/agent-skills/tree/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-native-skills), Vercel and contributors | MIT |
| `crates/infrastructure/tests/fixtures/casaos/Apps/*/docker-compose.yml` (4 apps, tests only) | [IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore), © IceWhale Technology | Apache-2.0 (see `LICENSE` in the same folder) |
| `web/public/wallpapers/*.webp` (8 photos: bahamas-shallows, bahamas-blue, patagonia-ice, andes-snow, aurora-green, aurora-limb, orbit-sunset, twilight-limb) | NASA Image and Video Library, ISS crew Earth observations (`iss064e002482`, `iss069e022551`, `iss030e091253`, `iss037e005104`, `iss030e119777`, `iss062e148363`, `iss028e007274`, `iss023e057948`), courtesy of NASA; resized and cropped | Public domain (NASA media guidelines; no NASA endorsement implied) |
| `web/public/wallpapers/*.webp` (9 more: andros-reefs, cloud-sea, sahara-dunes, city-lights, blue-limb, cosmic-cliffs, pillars, deep-field, saturn-shadow) | NASA Image and Video Library: ISS crew Earth observations (`iss036e032513`, `iss039e012534`, `iss005e11189`, `iss029e012564`, `iss022e052281`); Webb "Cosmic Cliffs" in the Carina Nebula (`carina_nebula`, NASA, ESA, CSA, STScI); Hubble "Pillars of Creation" (`GSFC_20171208_Archive_e000842`, NASA, ESA, Hubble Heritage Team) and eXtreme Deep Field (`GSFC_20171208_Archive_e001061`, NASA, ESA); Cassini "A Splendor Seldom Seen" (`PIA14934`, NASA/JPL-Caltech/Space Science Institute); resized and cropped | Public domain (NASA media guidelines; no NASA endorsement implied) |
| `web/public/wallpapers/*.webp` (20 landscapes: moraine-peaks, turquoise-lake, azure-lake, matterhorn, half-dome, yosemite-valley, namib-dunes, paradise-beach, coast-arch, cliff-coast, frozen-forest, misty-forest, blue-ridges, amber-ridges, pink-peaks, golden-valley, aurora-forest, lofoten-aurora, mossy-falls, canyon-valley) | Photos first published on Unsplash before June 2017, via Wikimedia Commons; photographer and source of each in [docs/wallpapers.md](docs/wallpapers.md); resized and cropped | CC0 1.0 |
| Nunito and Inter variable fonts (bundled into the web build via `@fontsource-variable/nunito` and `@fontsource-variable/inter`) | [Nunito](https://github.com/googlefonts/nunito) © The Nunito Project Authors; [Inter](https://github.com/rsms/inter) © The Inter Project Authors; packaged by [Fontsource](https://fontsource.org) | SIL Open Font License 1.1 (font files), MIT (Fontsource packaging) |
| `web/src/design/icons/packs/*.json` (the alternative icon packs in Settings > Appearance; SVG paths of the catalog icons, extracted by `web/scripts/icon-packs` from the `@iconify-json/*` packages) | [Lucide](https://github.com/lucide-icons/lucide) © Lucide Contributors; [Phosphor](https://github.com/phosphor-icons/core) © Phosphor Icons; [Tabler Icons](https://github.com/tabler/tabler-icons) © Paweł Kuna; [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) © Microsoft Corporation; [Material Symbols](https://github.com/google/material-design-icons) © Google; [MingCute](https://github.com/Richard9394/MingCute) © MingCute Design; packaged by [Iconify](https://github.com/iconify/icon-sets) | ISC (Lucide), MIT (Phosphor, Tabler, Fluent), Apache-2.0 (Material Symbols, MingCute) |

## CasaOS AppStore
The store catalog is read from [IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore), Apache-2.0, © IceWhale Technology. LarOS downloads the catalog at run time; the only files from that repository kept here are four test samples, listed in the table above.

## LarOS selection

The [store images](web/public/images/store) include application icons from the upstream
containers and original screenshots of disposable installations with sample data.
The projects retain their names and marks. See the [MIT notices](web/public/images/store/NOTICE.txt)
for [Excalidraw](https://github.com/excalidraw/excalidraw), [Gitea](https://github.com/go-gitea/gitea),
[Uptime Kuma](https://github.com/louislam/uptime-kuma), [Memos](https://github.com/usememos/memos)
and [OmniTools](https://github.com/iib0011/omni-tools).

See the [directory artwork sources](docs/features/store-media.md) for the additional
applications. The local flatnotes screenshots use sample notes.
