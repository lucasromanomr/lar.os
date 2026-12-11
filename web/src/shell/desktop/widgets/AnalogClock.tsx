import { handAngles, wallTime } from "./clock";
import styles from "./Clock.module.css";

type Props = {
  date: Date;
  /** Time zone to show; local time when left out. */
  zone?: string;
  /** Width and height in pixels. */
  size: number;
  /** Draw the second hand. */
  seconds: boolean;
  /** Spoken time, since the face itself is a picture. */
  label: string;
};

const TICKS = Array.from({ length: 12 }, (_, i) => i * 30);

/** A round clock face with hour ticks and hands, drawn in the widget's text colours. */
export function AnalogClock({ date, zone, size, seconds, label }: Props) {
  const time = wallTime(date, zone);
  const angle = handAngles(time.hours, time.minutes, time.seconds);
  return (
    <svg className={styles.face} viewBox="0 0 100 100" width={size} height={size} role="img" aria-label={label}>
      <circle className={styles.dial} cx="50" cy="50" r="48" />
      {TICKS.map((deg) => (
        <line key={deg} className={deg % 90 === 0 ? styles.tickMajor : styles.tick} x1="50" y1="6" x2="50" y2={deg % 90 === 0 ? 14 : 11} transform={`rotate(${deg} 50 50)`} />
      ))}
      <line className={styles.hour} x1="50" y1="50" x2="50" y2="27" transform={`rotate(${angle.hour} 50 50)`} />
      <line className={styles.minute} x1="50" y1="50" x2="50" y2="14" transform={`rotate(${angle.minute} 50 50)`} />
      {seconds && <line className={styles.second} x1="50" y1="58" x2="50" y2="10" transform={`rotate(${angle.second} 50 50)`} />}
      <circle className={styles.pin} cx="50" cy="50" r="2.6" />
    </svg>
  );
}
