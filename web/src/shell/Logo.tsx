/** The Lar mark: a rounded roof over a warm doorway. */
export function Logo({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="lar-logo" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f6b26b" />
          <stop offset="1" stopColor="#d4583a" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="16" fill="url(#lar-logo)" />
      <path
        d="M14 31 32 16l18 15"
        fill="none"
        stroke="#fff"
        strokeWidth="5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path d="M21 30v16a3 3 0 0 0 3 3h16a3 3 0 0 0 3-3V30" fill="none" stroke="#fff" strokeWidth="5" strokeLinejoin="round" />
      <rect x="28" y="37" width="8" height="12" rx="4" fill="#fff" />
    </svg>
  );
}
