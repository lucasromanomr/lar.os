import { useServerSettings } from "@/shell/common/useServerSettings";
import { SoftwareUpdateGroup } from "./SoftwareUpdateGroup";
import styles from "../Settings.module.css";

export function SoftwareUpdatePage() {
  const settings = useServerSettings();
  return <div className={styles.page}><SoftwareUpdateGroup settings={settings} showTitle={false} /></div>;
}
