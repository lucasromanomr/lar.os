// Keyboard hints shown in menus: ⌘ on Apple devices, Ctrl elsewhere.

/** True on macOS, iPadOS and iOS, where the command key is ⌘. */
export function isApple(platform: string = globalThis.navigator?.platform ?? ""): boolean {
  return /mac|iphone|ipad|ipod/i.test(platform);
}

/** "⌘C" on Apple devices, "Ctrl+C" elsewhere. */
export function modKey(key: string, apple = isApple()): string {
  return apple ? `⌘${key}` : `Ctrl+${key}`;
}
