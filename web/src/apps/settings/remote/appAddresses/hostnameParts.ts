/** Splits a hostname after its dots and hyphens, with where each part starts. */
export function hostnameParts(hostname: string) {
  return Array.from(hostname.matchAll(/[^.-]+[.-]?|[.-]/gu), ({ 0: text, index }) => ({ text, start: index }));
}
