/** Horizontal usage bar; turns amber above 80 % and red above 90 %. */
export function Meter({ percent, label }: { percent: number; label: string }) {
  const level = percent >= 90 ? " is-critical" : percent >= 80 ? " is-warning" : "";
  return (
    <div
      className={`meter${level}`}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(percent)}
    >
      <div className="meter-fill" style={{ width: `${percent}%` }} />
    </div>
  );
}
