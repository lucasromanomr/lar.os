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

type Props = { vm: VmDto; model: VmsModel; onDelete: () => void };

/** One machine: its state, the main power action as a button and the rest in a menu. */
export function VmRow({ vm, model, onDelete }: Props) {
  const busy = model.busy !== null;
  const look = stateLook(vm.state);
  const [main, ...rest] = powerActions(vm.state);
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
