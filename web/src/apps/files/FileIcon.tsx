// Folder and document icons for the Files app, drawn for Lar.

import { useId } from "react";
import { type FileKind, extension } from "./model";

const BADGE: Partial<Record<FileKind, string>> = {
  pdf: "#e5483d",
  sheet: "#27a85a",
  code: "#5b5fd6",
  text: "#3d8bf0",
  archive: "#8a6a4a",
  file: "#8e8e93",
};

function Page({ id, children, dark = false }: { id: string; children?: React.ReactNode; dark?: boolean }) {
  return (
    <>
      <defs>
        <linearGradient id={`${id}-p`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={dark ? "#3a3a3e" : "#ffffff"} />
          <stop offset="1" stopColor={dark ? "#1e1e21" : "#f1f2f4"} />
        </linearGradient>
      </defs>
      <path
        d="M15 5h24l13 13v38a3 3 0 0 1-3 3H15a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3z"
        fill={`url(#${id}-p)`}
        stroke="rgb(0 0 0 / 0.18)"
        strokeWidth="0.8"
      />
      <path d="M39 5v10a3 3 0 0 0 3 3h10z" fill={dark ? "#555" : "#e3e5e9"} stroke="rgb(0 0 0 / 0.14)" strokeWidth="0.8" />
      {children}
    </>
  );
}

export function FileIcon({ kind, name, size = 64 }: { kind: FileKind; name: string; size?: number }) {
  const id = `f${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  let body: React.ReactNode;

  if (kind === "folder") {
    body = (
      <>
        <defs>
          <linearGradient id={`${id}-b`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#5fb4f2" />
            <stop offset="1" stopColor="#3d95e3" />
          </linearGradient>
          <linearGradient id={`${id}-f`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#8fd0fc" />
            <stop offset="1" stopColor="#5cb0f2" />
          </linearGradient>
        </defs>
        <path d="M5 15a4 4 0 0 1 4-4h14.6a4 4 0 0 1 2.9 1.2l3 3.1H55a4 4 0 0 1 4 4V50H5z" fill={`url(#${id}-b)`} />
        <path d="M4 23.5a3.5 3.5 0 0 1 3.5-3.5h49a3.5 3.5 0 0 1 3.5 3.5V51a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4z" fill={`url(#${id}-f)`} />
        <path d="M7.5 20.6h49" stroke="#fff" strokeOpacity="0.55" strokeWidth="1" />
      </>
    );
  } else if (kind === "image") {
    body = (
      <Page id={id}>
        <defs>
          <linearGradient id={`${id}-sky`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#7cc6ff" />
            <stop offset="1" stopColor="#c8e8ff" />
          </linearGradient>
        </defs>
        <rect x="16" y="24" width="32" height="26" rx="2" fill={`url(#${id}-sky)`} />
        <circle cx="40" cy="31" r="3.2" fill="#ffd84d" />
        <path d="M16 46l9-10 7 7 5-4 11 9v0.5a2 2 0 0 1-2 2H18a2 2 0 0 1-2-2z" fill="#3fae5a" />
      </Page>
    );
  } else if (kind === "video") {
    body = (
      <Page id={id} dark>
        <rect x="16" y="26" width="32" height="22" rx="3" fill="#111" />
        <path d="M29 31.5v11l9-5.5z" fill="#fff" />
        <g fill="#fff" opacity="0.5">
          {[18, 24, 30, 36, 42].map((x) => (
            <rect key={x} x={x} y="23" width="3" height="1.6" rx="0.5" />
          ))}
        </g>
      </Page>
    );
  } else if (kind === "audio") {
    body = (
      <Page id={id}>
        <circle cx="32" cy="38" r="13" fill="#ff3b6b" />
        <path d="M29 44.5V32l8-2v11.5" fill="none" stroke="#fff" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
        <circle cx="27.5" cy="44.5" r="2.4" fill="#fff" />
        <circle cx="35.5" cy="41.5" r="2.4" fill="#fff" />
      </Page>
    );
  } else if (kind === "disk") {
    body = (
      <>
        <defs>
          <linearGradient id={`${id}-d`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#f4f4f6" />
            <stop offset="1" stopColor="#c7c8cd" />
          </linearGradient>
        </defs>
        <rect x="8" y="16" width="48" height="34" rx="6" fill={`url(#${id}-d)`} stroke="rgb(0 0 0 / 0.2)" strokeWidth="0.8" />
        <path d="M8 40h48" stroke="rgb(0 0 0 / 0.12)" />
        <circle cx="48" cy="45" r="1.8" fill="#4cd964" />
        <rect x="14" y="43.5" width="16" height="3" rx="1.5" fill="rgb(0 0 0 / 0.18)" />
      </>
    );
  } else {
    const ext = extension(name).slice(0, 4).toUpperCase();
    const color = BADGE[kind] ?? BADGE.file;
    body = (
      <Page id={id}>
        {kind === "archive" ? (
          <g fill="#9b9ba1">
            {[10, 16, 22, 28, 34].map((y) => (
              <rect key={y} x={y % 12 === 10 ? 29 : 32} y={y} width="3" height="3" />
            ))}
          </g>
        ) : (
          <g stroke="rgb(0 0 0 / 0.12)" strokeWidth="1.6" strokeLinecap="round">
            {[24, 29, 34, 39].map((y, i) => (
              <path key={y} d={`M18 ${y}h${i === 3 ? 16 : 28}`} />
            ))}
          </g>
        )}
        {ext && (
          <>
            <rect x="15" y="45" width="34" height="10" rx="2.5" fill={color} />
            <text x="32" y="52.6" textAnchor="middle" fontSize="7" fontWeight="700" fill="#fff" fontFamily="var(--font)">
              {ext}
            </text>
          </>
        )}
      </Page>
    );
  }

  return (
    <svg className="file-icon" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      {body}
    </svg>
  );
}
