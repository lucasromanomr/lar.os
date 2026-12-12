import { useState } from "react";
import type { AppNetworkDto, AppSettingsDto, GpuDto, ImagePolicyDto, RestartPolicyDto } from "@/api/appJobs";
import { Button, ChoiceField, ListGroup, ListRow, Section, type SegmentedOption, SheetFooter, TextField, Toggle } from "@/design";
import { setAddressBar, useAddressBar } from "@/apps/web/addressBar";
import { webWindowId } from "@/apps/web/windowIds";
import { t } from "@/i18n";
import { useSaveSettings } from "./advanced/useSaveSettings";
import { SaveFeedback } from "./SaveFeedback";
import { draftOf, gpuSummary, patchOf, restartsApp, type SettingsDraft } from "./draft";
import { ReadOnlyFolders } from "./ReadOnlyFolders";
import styles from "./AppSettings.module.css";

type Props = {
  appId: string;
  initial: AppSettingsDto;
  /** The server's GPU hardware; `null` while unknown. */
  gpu: GpuDto | null;
  busy: boolean;
  /** The server saved new settings. */
  onSaved?: (settings: AppSettingsDto) => void;
};

const RESTARTS: readonly RestartPolicyDto[] = ["file", "no", "always", "unless-stopped", "on-failure"];
const NETWORKS: readonly AppNetworkDto[] = ["default", "host", "shared"];
const IMAGE_POLICIES: readonly ImagePolicyDto[] = ["follow", "pinned"];

function useRuntimeForm({ appId, initial, onSaved }: Props) {
  const [source, setSource] = useState(initial);
  const [saved, setSaved] = useState(initial);
  const [draft, setDraft] = useState(() => draftOf(initial));
  const { sending, state, save } = useSaveSettings(appId);

  const patch = patchOf(saved, draft);
  const changed = patch !== "memory" && Object.keys(patch).length > 0;
  // After a rollback restore clean inputs, keeping an unsaved draft on this page.
  if (source !== initial) {
    setSource(initial);
    setSaved(initial);
    if (!changed && patch !== "memory") setDraft(draftOf(initial));
  }
  const set = <K extends keyof SettingsDraft>(key: K, value: SettingsDraft[K]) => setDraft({ ...draft, [key]: value });
  const submit = async () => {
    if (patch === "memory") return;
    const next = await save(patch);
    if (!next) return;
    setSaved(next);
    setDraft((current) => current === draft ? draftOf(next) : current);
    onSaved?.(next);
  };

  return { saved, draft, patch, changed, sending, state, set, submit };
}

/** The settings form of one app, starting from the latest saved settings. */
export function SettingsForm(props: Props) {
  const { gpu, busy } = props;
  const windowId = webWindowId(props.appId);
  const barVisible = useAddressBar(windowId);
  const { saved, draft, patch, changed, sending, state, set, submit } = useRuntimeForm(props);
  return (
    <Section inset={false} title={t("installed.settings.runtime")}>
      <ListGroup>
        <ListRow
          title={t("installed.settings.autoUpdate")}
          subtitle={<span className={styles.hint}>{t("installed.settings.autoUpdateHint")}</span>}
          trailing={<Toggle label={t("installed.settings.autoUpdate")} checked={draft.autoUpdate} onChange={(on) => set("autoUpdate", on)} />}
        />
        <ListRow
          title={t("installed.settings.openInWindow")}
          subtitle={<span className={styles.hint}>{t("installed.settings.openInWindowHint")}</span>}
          trailing={<Toggle label={t("installed.settings.openInWindow")} checked={draft.openInWindow} onChange={(on) => set("openInWindow", on)} />}
        />
        {draft.openInWindow && (
          <ListRow
            title={t("webPage.addressBar")}
            subtitle={t("webPage.addressBarHint")}
            trailing={<Toggle label={t("webPage.addressBar")} checked={barVisible} onChange={(on) => setAddressBar(windowId, on)} />}
          />
        )}
        <ListRow
          title={t("installed.settings.memory")}
          subtitle={t("installed.settings.memoryHint")}
          trailing={
            <TextField
              label={t("installed.settings.memory")}
              hideLabel
              inputMode="numeric"
              className={styles.memory}
              value={draft.memoryMib}
              placeholder={t("installed.defaults.compose")}
              error={patch === "memory" ? t("installed.settings.memoryError") : undefined}
              onChange={(e) => set("memoryMib", e.currentTarget.value)}
            />
          }
        />
        <ListRow
          title={t("installed.settings.gpu")}
          subtitle={gpu?.available ? t("installed.settings.gpuFound", { devices: gpuSummary(gpu) }) : t("installed.settings.gpuNone")}
          trailing={
            <Toggle
              label={t("installed.settings.gpu")}
              checked={draft.gpu === "auto"}
              disabled={!gpu?.available && draft.gpu !== "auto"}
              onChange={(on) => set("gpu", on ? "auto" : "none")}
            />
          }
        />
      </ListGroup>
      <div className={styles.choices}>
        <Choice label={t("installed.settings.restart")} options={RESTARTS.map((value) => ({ value, label: t(`installed.restartPolicy.${value}`) }))} value={draft.restart} onChange={(v) => set("restart", v)} />
        <Choice label={t("installed.settings.network")} hint={t(`installed.networkHint.${draft.network}`)} options={NETWORKS.map((value) => ({ value, label: t(`installed.network.${value}`) }))} value={draft.network} onChange={(v) => set("network", v)} />
        <Choice label={t("installed.settings.imageUpdates")} hint={t(`installed.imagePolicyHint.${draft.imagePolicy}`)} options={IMAGE_POLICIES.map((value) => ({ value, label: t(`installed.imagePolicy.${value}`) }))} value={draft.imagePolicy} onChange={(v) => set("imagePolicy", v)} />
      </div>
      <ReadOnlyFolders files={saved.fileServices ?? []} binds={saved.binds} readOnly={draft.readOnly} onChange={(readOnly) => set("readOnly", readOnly)} />
      <SheetFooter
        cancel={t("common.close")}
        start={
          <>
            {patch !== "memory" && restartsApp(patch) && <span>{t("installed.settings.restartNote")}</span>}
            <SaveFeedback state={state} changed={changed || patch === "memory"} />
          </>
        }
      >
        <Button variant="primary" disabled={!changed || sending || busy} onClick={() => void submit()}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}

type ChoiceProps<T extends string> = { label: string; hint?: string; options: SegmentedOption<T>[]; value: T; onChange: (value: T) => void };

/** An adaptive labelled choice with an optional hint. */
function Choice<T extends string>({ label, hint, options, value, onChange }: ChoiceProps<T>) {
  return (
    <div className={styles.choice}>
      <span className={styles.label}>{label}</span>
      <ChoiceField label={label} options={options} value={value} onChange={onChange} />
      {hint && <span className={styles.hint}>{hint}</span>}
    </div>
  );
}
