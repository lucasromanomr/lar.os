import shared from "../Settings.module.css";
import { AppLogsGroup } from "./AppLogsGroup";

/**
 * Advanced: low-level tools for when something goes wrong or needs tuning, kept out of the
 * everyday pages. Each part is its own group component in this folder.
 */
export function AdvancedPage() {
  return (
    <div className={shared.page}>
      <AppLogsGroup />
    </div>
  );
}
