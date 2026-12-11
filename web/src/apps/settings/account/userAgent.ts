// Turns a browser's User-Agent into words a person recognises ("Safari on iPhone").

/** The kind of device, for the row's icon. */
export type DeviceKind = "phone" | "tablet" | "computer";

/** Browser and system names (proper nouns, the same in every language) and the device kind. */
export type Agent = { browser: string | null; os: string | null; device: DeviceKind };

const BROWSERS: ReadonlyArray<[RegExp, string]> = [
  [/\bEdg(?:e|A|iOS)?\//, "Edge"],
  [/\b(?:OPR|Opera)\//, "Opera"],
  [/\bSamsungBrowser\//, "Samsung Internet"],
  [/\b(?:Firefox|FxiOS)\//, "Firefox"],
  [/\b(?:Chrome|CriOS|Chromium)\//, "Chrome"],
  [/\bSafari\//, "Safari"],
  [/\bLarOS\//, "LarOS"],
];

const SYSTEMS: ReadonlyArray<[RegExp, string, DeviceKind]> = [
  [/\biPhone\b/, "iPhone", "phone"],
  [/\biPad\b/, "iPad", "tablet"],
  [/\bAndroid\b.*\bMobile\b/, "Android", "phone"],
  [/\bAndroid\b/, "Android", "tablet"],
  [/\bCrOS\b/, "ChromeOS", "computer"],
  [/\bMac OS X\b|\bMacintosh\b/, "Mac", "computer"],
  [/\bWindows\b/, "Windows", "computer"],
  [/\bLinux\b/, "Linux", "computer"],
];

/** Reads browser, system and device kind; unknown parts are `null` (a computer by default). */
export function describeAgent(userAgent: string | null): Agent {
  const ua = userAgent ?? "";
  const browser = BROWSERS.find(([re]) => re.test(ua))?.[1] ?? null;
  const system = SYSTEMS.find(([re]) => re.test(ua));
  return { browser, os: system?.[1] ?? null, device: system?.[2] ?? "computer" };
}
