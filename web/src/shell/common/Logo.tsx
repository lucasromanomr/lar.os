/** The LarOS app icon. Decorative wherever its name is printed next to it. */
export function Logo({ size = 64, className }: { size?: number; className?: string }) {
  return <img src="/icon.svg" alt="" width={size} height={size} className={className} draggable={false} />;
}
