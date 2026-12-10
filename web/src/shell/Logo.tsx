import { AboutIcon } from "./icons";

/**
 * The Lar mark. `mono` is the single-colour house used in the menu bar (it follows the text
 * colour); otherwise it is the full-colour app tile.
 */
export function Logo({ className, mono = false }: { className?: string; mono?: boolean }) {
  if (mono) {
    return (
      <svg className={className} viewBox="0 0 20 20" aria-hidden="true">
        <path
          d="M10 2.2 1.9 9a.9.9 0 0 0 1.16 1.38L4 9.6V16a1.8 1.8 0 0 0 1.8 1.8h2.7v-4.6a1.5 1.5 0 0 1 3 0v4.6h2.7A1.8 1.8 0 0 0 16 16V9.6l.94.78A.9.9 0 0 0 18.1 9z"
          fill="currentColor"
        />
      </svg>
    );
  }
  return (
    <span className={className}>
      <AboutIcon />
    </span>
  );
}
