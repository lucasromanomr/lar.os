import type { VmDto } from "@/api/generated/VmDto";
import type { VmPowerActionDto } from "@/api/generated/VmPowerActionDto";
import { vmsApi } from "@/api/vms";
import { AppIcon, Badge, Button, IconButton, ListRow, Menu, type MenuItem } from "@/design";
import { Ellipsis, Monitor } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import type { VmsModel } from "./useVms";
import styles from "./VirtualMachines.module.css";
import { actionKey, powerActions, stateLook } from "./vmText";

const MiB = 1024 ** 2;

type Props = { vm: VmDto; model: VmsModel; onDelete: () => void; onConsole: () => void };

/**
 * One machine: its state, its main action as a button and the rest in a menu. A machine that
 * is on shows its screen as the main action; its power actions all move to the menu.
 */
export function VmRow({ vm, model, onDelete, onConsole }: Props) {
  const busy = model.busy !== null;
  const look = stateLook(vm.state);
  const hasScreen = vm.state === "running" || vm.state === "paused";
  const actions = powerActions(vm.state);
  const main = vm.state === "running" ? undefined : actions[0];
  const rest = main ? actions.slice(1) : actions;
  const power = (action: VmPowerActionDto) => void model.run(`power:${vm.name}`, () => vmsApi.power(vm.name, action));
  const off = vm.state === "shutOff" || vm.state === "crashed";
  const items: MenuItem[] = [
    ...rest.map((action) => ({ label: t(actionKey(action, vm.state)), danger: action === "forceOff", disabled: busy, onSelect: () => power(action) })),
    { label: t("vms.autostart"), checked: vm.autostart, disabled: busy,
      onSelect: () => void model.run(`autostart:${vm.name}`, () => vmsApi.setAutostart(vm.name, !vm.autostart)) },
    { kind: "separator" },
    { label: t("vms.delete"), danger: true, disabled: busy || !off, onSelect: onDelete },
  ];
  const details = t("vms.details", { cpus: vm.vcpus, memory: formatBytes(vm.memoryMib * MiB, locale) });
  return (
    <ListRow
      leading={<AppIcon icon={Monitor} tone="purple" size={30} />}
      title={vm.name}
      subtitle={<span className={styles.subtitle}><Badge tone={look.tone} dot>{t(look.key)}</Badge>{details}</span>}
      trailing={
        <span className={styles.actions}>
          {hasScreen && (
            <Button size="sm" variant="secondary" disabled={busy} onClick={onConsole}>{t("vms.console.open")}</Button>
          )}
          {main && (
            <Button size="sm" variant={main === "start" ? "primary" : "secondary"} disabled={busy} onClick={() => power(main)}>
              {t(actionKey(main, vm.state))}
            </Button>
          )}
          <Menu align="end" items={items}
            trigger={<IconButton label={t("vms.more", { name: vm.name })} variant="ghost"><Ellipsis aria-hidden="true" /></IconButton>} />
        </span>
      }
    />
  );
}
