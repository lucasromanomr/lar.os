/**
 * A MAC address as the server stores it (`AA:BB:CC:DD:EE:FF`): six hex pairs separated by `:`
 * or `-`, or not at all. All-zero, broadcast and multicast addresses are refused (`null`).
 */
export function normalizeMac(raw: string): string | null {
  const hex = raw.trim().replace(/[:-]/g, "");
  if (!/^[0-9a-fA-F]{12}$/.test(hex)) return null;
  const pairs = (hex.toUpperCase().match(/../g) ?? []);
  const first = Number.parseInt(pairs[0] ?? "00", 16);
  if (/^0+$/.test(hex) || (first & 1) === 1) return null; // zero, or the multicast bit (also set in broadcast)
  return pairs.join(":");
}
