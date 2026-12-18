import { CalendarClock } from "@/design/icons";
import { useCallback, useRef, useState } from "react";
import { powerApi } from "@/api/power";
import { AppIcon, ListGroup, ListRow, Segmented, Select, TextField } from "@/design";
import { locale, t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { WEEKDAYS, type ScheduleForm, isValidTime, scheduleForm, scheduleInput, weekdayName } from "./schedule";
import styles from "./Energy.module.css";

/** A daily or weekly restart or shutdown; every change is saved at once. */
export function ScheduleGroup() {
  const load = useCallback(() => powerApi.schedule(), []);
  const schedule = useResource(load);
  const action = useAction();
  // Unsaved edits (an incomplete time, a request on its way); otherwise the saved schedule.
  const [pending, setPending] = useState<ScheduleForm | null>(null);
  const form = pending ?? (schedule.data && scheduleForm(schedule.data));

  // One request at a time; edits made meanwhile wait, and only the newest of them is sent next.
  const saving = useRef(false);
  const queued = useRef<{ draft: ScheduleForm; body: ScheduleForm } | null>(null);
  const send = (draft: ScheduleForm, body: ScheduleForm) => {
    if (saving.current) {
      queued.current = { draft, body };
      return;
    }
    saving.current = true;
    void action.run("schedule", async () => schedule.set(await powerApi.saveSchedule(scheduleInput(body)))).then(() => {
      saving.current = false;
      const next = queued.current;
      queued.current = null;
      if (next) send(next.draft, next.body);
      // Done (or refused): show the saved values, unless the user has edited since.
      else setPending((current) => (current === draft ? null : current));
    });
  };

  const save = (change: Partial<ScheduleForm>) => {
    if (!form) return;
    const draft = { ...form, ...change };
    setPending(draft);
    // "Off" does not need a time: with the field cleared, the saved one goes along.
    const time = draft.mode === "off" && !isValidTime(draft.time) ? (schedule.data?.time ?? "") : draft.time;
    if (isValidTime(time)) send(draft, { ...draft, time });
  };

  const nextRun = schedule.data?.nextRun;
  const footer = action.error ?? (nextRun ? t("settings.energy.schedule.next", {
    when: new Intl.DateTimeFormat(locale, { weekday: "long", hour: "2-digit", minute: "2-digit" }).format(new Date(nextRun)),
  }) : t("settings.energy.schedule.hint"));
  const modes = (["off", "daily", "weekly"] as const).map((value) => ({ value, label: t(`settings.energy.schedule.${value}`) }));
  const actions = (["restart", "shutdown"] as const).map((value) => ({ value, label: t(`settings.energy.${value}`) }));
  const days = WEEKDAYS.map((value) => ({ value, label: weekdayName(value, locale) }));

  return (
    <ListGroup anchor="settings.energy.schedule" title={t("settings.energy.schedule")} footer={<span className={action.error ? styles.error : undefined}>{footer}</span>}>
      <ListRow leading={<AppIcon icon={CalendarClock} tone="purple" size={30} />} title={t("settings.energy.schedule.repeat")}
        trailing={form ? <Segmented label={t("settings.energy.schedule.repeat")} options={modes} value={form.mode} onChange={(mode) => save({ mode })} /> : "…"} />
      {form && form.mode !== "off" && (
        <>
          <ListRow title={t("settings.energy.schedule.action")}
            trailing={<Segmented label={t("settings.energy.schedule.action")} options={actions} value={form.action} onChange={(a) => save({ action: a })} />} />
          {form.mode === "weekly" && (
            <ListRow title={t("settings.energy.schedule.weekday")}
              trailing={<Select label={t("settings.energy.schedule.weekday")} hideLabel className={styles.dayField} options={days} value={form.weekday} onChange={(weekday) => save({ weekday })} />} />
          )}
          <ListRow title={t("settings.energy.schedule.time")} subtitle={t("settings.energy.schedule.timeHint")}
            trailing={<TextField label={t("settings.energy.schedule.time")} hideLabel type="time" className={styles.timeField} value={form.time}
              onChange={(e) => save({ time: e.target.value })} />} />
        </>
      )}
    </ListGroup>
  );
}
