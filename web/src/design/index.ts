// Public surface of the LarOS design system. Apps import from "@/design" only, never from a
// component's own file, so components can move or split without touching their users.
// Styles: import "@/design/base/index.css" once in main.tsx.

export { AppIcon, type AppIconProps, type Tone } from "./components/AppIcon/AppIcon";
export { Badge, type BadgeProps, type BadgeTone } from "./components/Badge/Badge";
export { BarChart, type BarChartProps, type BarDatum } from "./components/BarChart/BarChart";
export { Button, LinkButton, type ButtonProps, type LinkButtonProps } from "./components/Button/Button";
export { Card, type CardProps } from "./components/Card/Card";
export { Dialog, type DialogProps } from "./components/Dialog/Dialog";
export { EmptyState, type EmptyStateProps } from "./components/EmptyState/EmptyState";
export { IconButton, type IconButtonProps } from "./components/IconButton/IconButton";
export { ListGroup, type ListGroupProps } from "./components/ListGroup/ListGroup";
export { ListRow, type ListRowProps } from "./components/ListGroup/ListRow";
export { ContextMenuArea, Menu, type MenuItem, type MenuProps } from "./components/Menu/Menu";
export { clampPercent, usageLevel, type UsageLevel } from "./components/Progress/level";
export { ProgressBar, type ProgressBarProps } from "./components/Progress/ProgressBar";
export { Ring, type RingProps } from "./components/Progress/Ring";
export { QrCode, type QrCodeProps } from "./components/QrCode/QrCode";
export { Select, type SelectOption, type SelectProps } from "./components/Select/Select";
export { ChoiceField } from "./components/Segmented/ChoiceField";
export { Segmented, type SegmentedOption, type SegmentedProps } from "./components/Segmented/Segmented";
export { Sheet, type SheetProps } from "./components/Sheet/Sheet";
export { SheetFooter, SheetPage, type SheetFooterProps } from "./components/Sheet/SheetFooter";
export type { SheetNavItem, SheetNavProps } from "./components/Sheet/SheetNav";
export { Sidebar, SidebarSection, type SidebarProps } from "./components/Sidebar/Sidebar";
export { SidebarItem, type SidebarItemProps } from "./components/Sidebar/SidebarItem";
export { Skeleton, type SkeletonProps } from "./components/Skeleton/Skeleton";
export { Sparkline, type SparklineProps, type SparklineSeries } from "./components/Sparkline/Sparkline";
export { LoadingView } from "./components/Spinner/LoadingView";
export { Spinner } from "./components/Spinner/Spinner";
export { SearchField, type SearchFieldProps } from "./components/TextField/SearchField";
export { TextArea, type TextAreaProps } from "./components/TextField/TextArea";
export { TextField, type TextFieldProps } from "./components/TextField/TextField";
export { Toggle, type ToggleProps } from "./components/Toggle/Toggle";
export { Tooltip, type TooltipProps } from "./components/Tooltip/Tooltip";

export { Panel } from "./layouts/Panel/Panel";
export { PageHeader, type PageHeaderProps } from "./layouts/PageHeader/PageHeader";
export { Section, type SectionProps } from "./layouts/Section/Section";
export { SplitView, type SplitViewProps } from "./layouts/SplitView/SplitView";

export { useElementWidth } from "./hooks/useElementWidth";
export { useMediaQuery } from "./hooks/useMediaQuery";
export { setSidebarOpen, useSidebarOpen } from "./hooks/useSidebarOpen";
export { TitleSlotContext, useTitleSlot } from "./hooks/titleSlot";
export { cx } from "./lib/cx";
export { focusWithoutKeyboard, touchScreen } from "./lib/touchFocus";
export { radioGroupItems, type RadioItemProps } from "./lib/radioGroup";
export { dropTargetProps, type DropTarget } from "./lib/dropTarget";
export * from "./theme/appearance";
export { useAppearance } from "./theme/useAppearance";
export { animationsEnabled, initMotion, setAnimationsEnabled, useAnimations } from "./theme/motion";
export { DENSITIES, DENSITY_ORDER, type Density, initDensity, useDensity } from "./theme/density";
export { ICON_PACKS, type IconPack, initIconPack, useIconPack } from "./theme/iconPack";
export { IconPackSample } from "./icons/IconPackSample";
export { ICON_SCALE, ICON_SIZES, ICON_SIZE_ORDER, type IconSize, initIconSize, useDockIconSize, useIconScale, useIconSize } from "./theme/iconSize";
export { FONTS, type FontChoice, currentFont, initFont, setFont, useFont } from "./theme/fonts";

export { xtermTheme } from "./tokens/terminal";
