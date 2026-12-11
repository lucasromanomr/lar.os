// The icon sets offered in Settings > Appearance > Icons besides the built-in Hugeicons, and how
// generate.mjs reads each one from its @iconify-json package (dev dependency; only the catalog's
// icons are copied into web/src/design/icons/packs/<id>.json).
export const PACKS = [
  { id: "lucide", set: "lucide", suffixes: [""], stroke: true, license: "ISC", overrides: {} },
  { id: "phosphor", set: "ph", suffixes: [""], stroke: false, license: "MIT", overrides: { FolderOutput: "file-zip", FolderSync: "arrows-clockwise" } },
  { id: "tabler", set: "tabler", suffixes: [""], stroke: true, license: "MIT", overrides: { CloudMoon: "moon-stars", CloudSun: "sun-low" } },
  {
    id: "fluent", set: "fluent", suffixes: ["-24-regular", "-20-regular"], stroke: false, license: "MIT",
    overrides: { Download: "arrow-download", EthernetPort: "plug-connected", FolderPin: "folder", Gamepad2: "games", Wind: "weather-squalls" },
  },
  { id: "material", set: "material-symbols", suffixes: ["-outline-rounded", "-rounded"], stroke: false, license: "Apache-2.0",
    overrides: { ArrowRight: "arrow-forward", Globe: "language", Maximize2: "open-in-full", Minimize2: "close-fullscreen", SlidersHorizontal: "tune", WifiHigh: "network-wifi-3-bar" },
  },
  {
    id: "mingcute", set: "mingcute", suffixes: ["-line"], stroke: false, license: "Apache-2.0",
    overrides: { ArrowUpDown: "transfer-vertical", FileText: "document", KeyRound: "key-2", Minimize2: "fullscreen-exit", Minus: "minimize", Network: "share-2",
      Shield: "shield-shape", ShieldAlert: "safe-shield-2", ShieldCheck: "safe-shield", SlidersHorizontal: "settings-6", Smartphone: "cellphone", SunMoon: "contrast", Tablet: "cellphone-2-horizontal" },
  },
];
