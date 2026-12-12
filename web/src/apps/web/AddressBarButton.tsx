import { IconButton } from "@/design";
import { PanelTop } from "@/design/icons";
import { t } from "@/i18n";
import { setAddressBar, useAddressBar } from "./addressBar";

/** Stay in the title bar even when the page fills the rest of the window. */
export function AddressBarButton({ windowId }: { windowId: string }) {
  const visible = useAddressBar(windowId);
  return (
    <IconButton size="window" label={t(visible ? "webPage.hideAddressBar" : "webPage.addressBar")}
      aria-expanded={visible} onClick={() => setAddressBar(windowId, !visible)}
      onDoubleClick={(event) => event.stopPropagation()}>
      <PanelTop aria-hidden="true" />
    </IconButton>
  );
}
