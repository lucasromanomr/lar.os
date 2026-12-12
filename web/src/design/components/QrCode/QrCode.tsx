import { useMemo } from "react";
import { encode } from "uqr";
import { cx } from "../../lib/cx";
import styles from "./QrCode.module.css";

export type QrCodeProps = {
  /** Text to encode, such as an `otpauth://` URI. */
  value: string;
  /** Accessible name; the picture says nothing to a screen reader on its own. */
  label: string;
  className?: string;
};

/** Path of every dark module, one unit square each, on a grid of `size` units. */
export function qrPath(value: string): { size: number; path: string } {
  const { size, data } = encode(value, { ecc: "M", border: 2 });
  let path = "";
  data.forEach((row, y) => row.forEach((dark, x) => {
    if (dark) path += `M${x} ${y}h1v1h-1z`;
  }));
  return { size, path };
}

/** A QR code drawn as one SVG path, always dark on white so every camera reads it in dark mode too. */
export function QrCode({ value, label, className }: QrCodeProps) {
  const { size, path } = useMemo(() => qrPath(value), [value]);
  return (
    <svg className={cx(styles.qr, className)} viewBox={`0 0 ${size} ${size}`} role="img" aria-label={label}
      shapeRendering="crispEdges">
      <rect width={size} height={size} fill="var(--paper)" />
      <path d={path} fill="var(--ink)" />
    </svg>
  );
}
