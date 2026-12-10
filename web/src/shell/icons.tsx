// App icons drawn for Lar: each is a continuous-corner tile (superellipse, exponent 5) with its
// own gradient and glyph. All artwork is original.

import { type ReactNode, useId } from "react";

/** Superellipse |x|^5 + |y|^5 = 1 scaled to a 100 x 100 box. */
export const SQUIRCLE_PATH =
  "M100 50L99.96 66.8L99.83 72.14L99.61 76.01L99.31 79.12L98.92 81.75L98.44 84.05L97.87 86.08L97.2 87.89L96.44 89.52L95.58 91L94.61 92.33L93.53 93.53L92.33 94.61L91 95.58L89.52 96.44L87.89 97.2L86.08 97.87L84.05 98.44L81.75 98.92L79.12 99.31L76.01 99.61L72.14 99.83L66.8 99.96L50 100L33.2 99.96L27.86 99.83L23.99 99.61L20.88 99.31L18.25 98.92L15.95 98.44L13.92 97.87L12.11 97.2L10.48 96.44L9 95.58L7.67 94.61L6.47 93.53L5.39 92.33L4.42 91L3.56 89.52L2.8 87.89L2.13 86.08L1.56 84.05L1.08 81.75L0.69 79.12L0.39 76.01L0.17 72.14L0.04 66.8L0 50L0.04 33.2L0.17 27.86L0.39 23.99L0.69 20.88L1.08 18.25L1.56 15.95L2.13 13.92L2.8 12.11L3.56 10.48L4.42 9L5.39 7.67L6.47 6.47L7.67 5.39L9 4.42L10.48 3.56L12.11 2.8L13.92 2.13L15.95 1.56L18.25 1.08L20.88 0.69L23.99 0.39L27.86 0.17L33.2 0.04L50 0L66.8 0.04L72.14 0.17L76.01 0.39L79.12 0.69L81.75 1.08L84.05 1.56L86.08 2.13L87.89 2.8L89.52 3.56L91 4.42L92.33 5.39L93.53 6.47L94.61 7.67L95.58 9L96.44 10.48L97.2 12.11L97.87 13.92L98.44 15.95L98.92 18.25L99.31 20.88L99.61 23.99L99.83 27.86L99.96 33.2Z";

type Stop = [offset: number, color: string];

function Tile({ id, stops, children, angle = 90 }: { id: string; stops: Stop[]; children: ReactNode; angle?: number }) {
  const rad = (angle * Math.PI) / 180;
  return (
    <svg viewBox="0 0 100 100" className="app-glyph" aria-hidden="true">
      <defs>
        <linearGradient
          id={`${id}-bg`}
          x1={0.5 - Math.cos(rad) / 2}
          y1={0.5 - Math.sin(rad) / 2}
          x2={0.5 + Math.cos(rad) / 2}
          y2={0.5 + Math.sin(rad) / 2}
        >
          {stops.map(([o, c]) => (
            <stop key={o} offset={o} stopColor={c} />
          ))}
        </linearGradient>
        <linearGradient id={`${id}-gloss`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity="0.28" />
          <stop offset="0.5" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <clipPath id={`${id}-clip`}>
          <path d={SQUIRCLE_PATH} />
        </clipPath>
      </defs>
      <g clipPath={`url(#${id}-clip)`}>
        <rect width="100" height="100" fill={`url(#${id}-bg)`} />
        {children}
        <rect width="100" height="100" fill={`url(#${id}-gloss)`} opacity="0.55" />
      </g>
      <path d={SQUIRCLE_PATH} fill="none" stroke="#000" strokeOpacity="0.12" strokeWidth="0.8" />
    </svg>
  );
}

const useGid = () => `g${useId().replace(/[^a-zA-Z0-9]/g, "")}`;

export function FilesIcon() {
  const id = useGid();
  return (
    <Tile id={id} stops={[[0, "#7fd0ff"], [0.55, "#2b8ef0"], [1, "#1460d8"]]}>
      <defs>
        <linearGradient id={`${id}-back`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#e8f4ff" />
          <stop offset="1" stopColor="#b9dcff" />
        </linearGradient>
        <linearGradient id={`${id}-front`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ffffff" />
          <stop offset="1" stopColor="#dcedff" />
        </linearGradient>
      </defs>
      <path d="M20 30a5 5 0 0 1 5-5h16.5a5 5 0 0 1 3.6 1.5l3.4 3.5H75a5 5 0 0 1 5 5v36H20z" fill={`url(#${id}-back)`} />
      <path
        d="M17 41a5 5 0 0 1 5-5h56a5 5 0 0 1 5 5l-2.4 30a6 6 0 0 1-6 5.5H25.4a6 6 0 0 1-6-5.5z"
        fill={`url(#${id}-front)`}
        style={{ filter: "drop-shadow(0 -1px 1.5px rgb(0 40 120 / 0.25))" }}
      />
      <path
        d="M40 62.5 50 54l10 8.5M43.5 60.5v8.5h13v-8.5"
        fill="none"
        stroke="#2b7fe0"
        strokeWidth="3.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </Tile>
  );
}

export function TerminalIcon() {
  const id = useGid();
  return (
    <Tile id={id} stops={[[0, "#4b4b50"], [1, "#151517"]]}>
      <rect x="13" y="17" width="74" height="66" rx="7" fill="#0d0d0f" stroke="#fff" strokeOpacity="0.16" />
      <rect x="13" y="17" width="74" height="10" rx="7" fill="#fff" fillOpacity="0.1" />
      <path d="M23 41l10 8-10 8" fill="none" stroke="#e8fbe9" strokeWidth="4.6" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M39 59h17" stroke="#e8fbe9" strokeWidth="4.6" strokeLinecap="round" />
    </Tile>
  );
}

export function MonitorIcon() {
  const id = useGid();
  return (
    <Tile id={id} stops={[[0, "#3a3d44"], [1, "#0f1013"]]}>
      <defs>
        <linearGradient id={`${id}-line`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#3ee07a" />
          <stop offset="0.6" stopColor="#c7f04a" />
          <stop offset="1" stopColor="#ffb02e" />
        </linearGradient>
        <linearGradient id={`${id}-area`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#3ee07a" stopOpacity="0.45" />
          <stop offset="1" stopColor="#3ee07a" stopOpacity="0" />
        </linearGradient>
      </defs>
      <g stroke="#fff" strokeOpacity="0.08" strokeWidth="0.8">
        {[30, 45, 60, 75].map((y) => (
          <path key={y} d={`M12 ${y}H88`} />
        ))}
        {[30, 50, 70].map((x) => (
          <path key={x} d={`M${x} 20V82`} />
        ))}
      </g>
      <path d="M12 66l12-4 8 6 10-22 9 14 10-26 9 18 8-8 10 4V84H12z" fill={`url(#${id}-area)`} />
      <path
        d="M12 66l12-4 8 6 10-22 9 14 10-26 9 18 8-8 10 4"
        fill="none"
        stroke={`url(#${id}-line)`}
        strokeWidth="3.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </Tile>
  );
}

/** Gear outline with `teeth` rounded-ish teeth, centred at 50,50. */
function gearPath(teeth: number, outer: number, inner: number): string {
  const points: string[] = [];
  const step = (Math.PI * 2) / teeth;
  for (let i = 0; i < teeth; i++) {
    const a = i * step;
    const parts: [number, number][] = [
      [a - step * 0.5, inner],
      [a - step * 0.2, inner],
      [a - step * 0.13, outer],
      [a + step * 0.13, outer],
      [a + step * 0.2, inner],
    ];
    for (const [angle, r] of parts) {
      points.push(`${(50 + r * Math.cos(angle)).toFixed(2)} ${(50 + r * Math.sin(angle)).toFixed(2)}`);
    }
  }
  return `M${points.join("L")}Z`;
}

const GEAR_BIG = gearPath(16, 37, 31);

export function SettingsIcon() {
  const id = useGid();
  return (
    <Tile id={id} stops={[[0, "#eeeef2"], [1, "#9a9aa2"]]}>
      <defs>
        <linearGradient id={`${id}-gear`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#6c6c73" />
          <stop offset="1" stopColor="#3a3a40" />
        </linearGradient>
        <radialGradient id={`${id}-hub`}>
          <stop offset="0" stopColor="#f6f6f8" />
          <stop offset="1" stopColor="#c4c4ca" />
        </radialGradient>
      </defs>
      <circle cx="50" cy="50" r="41" fill="#2b2b30" opacity="0.9" />
      <path d={GEAR_BIG} fill={`url(#${id}-gear)`} stroke="#000" strokeOpacity="0.25" strokeWidth="0.6" />
      <circle cx="50" cy="50" r="22" fill={`url(#${id}-hub)`} />
      <g stroke="#8a8a92" strokeWidth="3" strokeLinecap="round">
        {[0, 60, 120].map((deg) => (
          <path key={deg} d="M50 32V68" transform={`rotate(${deg} 50 50)`} />
        ))}
      </g>
      <circle cx="50" cy="50" r="7" fill="#55555c" />
      <circle cx="50" cy="50" r="3" fill="#e9e9ee" />
    </Tile>
  );
}

export function StoreIcon() {
  const id = useGid();
  return (
    <Tile id={id} stops={[[0, "#5ec8ff"], [0.5, "#2a86ff"], [1, "#4b3cf0"]]}>
      <path d="M38 38v-4a12 12 0 0 1 24 0v4" fill="none" stroke="#fff" strokeWidth="4.5" strokeLinecap="round" />
      <path d="M26 38h48l-3.5 36a6 6 0 0 1-6 5.5H35.5a6 6 0 0 1-6-5.5z" fill="#fff" />
      <path
        d="M50 50l2.6 5.6 6.1.7-4.5 4.2 1.2 6.1L50 63.6l-5.4 3 1.2-6.1-4.5-4.2 6.1-.7z"
        fill="#2a86ff"
      />
    </Tile>
  );
}

export function AboutIcon() {
  const id = useGid();
  return (
    <Tile id={id} stops={[[0, "#ffbf6e"], [0.55, "#f2753f"], [1, "#d8413a"]]}>
      <path d="M24 50 50 28l26 22" fill="none" stroke="#fff" strokeWidth="6.5" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M33 47v22a4 4 0 0 0 4 4h26a4 4 0 0 0 4-4V47" fill="none" stroke="#fff" strokeWidth="6.5" strokeLinejoin="round" />
      <rect x="44.5" y="56" width="11" height="17" rx="5.5" fill="#fff" />
    </Tile>
  );
}

/** The Dock's Trash: a frosted bin, empty or with paper in it. */
export function TrashIcon({ full = false }: { full?: boolean }) {
  const id = useGid();
  return (
    <svg viewBox="0 0 100 100" className="app-glyph" aria-hidden="true">
      <defs>
        <linearGradient id={`${id}-body`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#d9dde3" stopOpacity="0.92" />
          <stop offset="0.5" stopColor="#f7f8fa" stopOpacity="0.95" />
          <stop offset="1" stopColor="#c9ced6" stopOpacity="0.92" />
        </linearGradient>
      </defs>
      {full && (
        <g>
          <path d="M33 22l14-6 8 10-12 8z" fill="#fff" stroke="#c8ccd2" />
          <path d="M50 20l16 2-2 14-16-3z" fill="#f2f2f2" stroke="#c8ccd2" />
        </g>
      )}
      <path d="M22 26h56l-6 62a5 5 0 0 1-5 4.5H33a5 5 0 0 1-5-4.5z" fill={`url(#${id}-body)`} stroke="#9aa0a8" strokeWidth="1" />
      <g stroke="#9aa0a8" strokeWidth="1.6" strokeLinecap="round" opacity="0.8">
        {[36, 45, 55, 64].map((x) => (
          <path key={x} d={`M${x} 36l${(x - 50) * 0.05} 48`} />
        ))}
      </g>
      <rect x="18" y="20" width="64" height="9" rx="4.5" fill="#eef0f3" stroke="#9aa0a8" strokeWidth="1" />
    </svg>
  );
}
