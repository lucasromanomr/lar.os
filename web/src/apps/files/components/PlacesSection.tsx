import { ArrowDown, ArrowUp, Clock, Download, FileText, Film, Folder, House, RotateCcw, Trash2, type IconComponent } from "@/design/icons";
import { AppIcon, SidebarItem, SidebarSection, type MenuItem, type Tone } from "@/design";
import { t } from "@/i18n";
import { useFilesPrefs } from "../hooks/useFilesPrefs";
import type { DropInto } from "../hooks/useDropInto";
import { savePlaces, useSidebarPlaces } from "../hooks/useSidebarPlaces";
import { sameLocation, type Location } from "../lib/history";
import { FAVORITES, locationTitle } from "../lib/places";
import { movePlace, removePlace } from "../lib/sidebarPlaces";

const LOOKS: Record<string, { icon: IconComponent; tone: Tone }> = {
  "": { icon: House, tone: "blue" },
  Documents: { icon: FileText, tone: "indigo" },
  Downloads: { icon: Download, tone: "green" },
  Media: { icon: Film, tone: "pink" },
};

const FALLBACK = { icon: Folder, tone: "blue" as Tone };

export type PlacesSectionProps = {
  location: Location;
  onSelect: (location: Location) => void;
  iconSize: number;
  onError: (text: string) => void;
  drop?: DropInto;
};

/** "Favorites": the pinned folders, each with a menu to reorder or remove it. */
export function PlacesSection({ location, onSelect, iconSize, onError, drop }: PlacesSectionProps) {
  const { showRecents } = useFilesPrefs();
  const places = useSidebarPlaces();
  const save = (next: readonly string[]) => savePlaces(next, () => onError(t("files.sidebar.saveFailed")));
  const menu = (path: string, index: number): MenuItem[] => [
    { label: t("files.sidebar.moveUp"), icon: <ArrowUp aria-hidden="true" />, disabled: index === 0, onSelect: () => save(movePlace(places, path, -1)) },
    { label: t("files.sidebar.moveDown"), icon: <ArrowDown aria-hidden="true" />, disabled: index === places.length - 1, onSelect: () => save(movePlace(places, path, 1)) },
    { kind: "separator" },
    { label: t("files.sidebar.remove"), icon: <Trash2 aria-hidden="true" />, onSelect: () => save(removePlace(places, path)) },
    { label: t("files.sidebar.reset"), icon: <RotateCcw aria-hidden="true" />, onSelect: () => save(FAVORITES.map((f) => f.path)) },
  ];
  return (
    <SidebarSection title={t("files.favorites")}>
      {showRecents && <SidebarItem
        label={t("files.recents.title")}
        icon={<AppIcon icon={Clock} tone="red" size={iconSize} />}
        selected={location.kind === "recents"}
        onSelect={() => onSelect({ kind: "recents" })}
      />}
      {places.map((path, index) => {
        const look = LOOKS[path] ?? FALLBACK;
        const target: Location = { kind: "dir", path };
        return (
          <SidebarItem
            key={path}
            label={locationTitle(target) || t("files.home")}
            icon={<AppIcon icon={look.icon} tone={look.tone} size={iconSize} />}
            selected={sameLocation(location, target)}
            onSelect={() => onSelect(target)}
            menu={menu(path, index)}
            dropTarget={drop?.folder(path)}
          />
        );
      })}
    </SidebarSection>
  );
}
