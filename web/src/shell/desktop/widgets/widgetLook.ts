// How the widget being drawn should look, handed from WidgetView to the Widget frame without
// threading it through every widget's props.
import { createContext, useContext } from "react";
import type { WidgetSize, WidgetStyle, WidgetTone } from "../../handheld/home/widgetModel";

/** Look of one widget: its style, the colour picked by the user (if any) and its size. */
export type WidgetLook = { style: WidgetStyle; tone: WidgetTone | null; size: WidgetSize };

export const WidgetLookContext = createContext<WidgetLook>({ style: "glass", tone: null, size: "small" });

/** The look of the widget around the caller. */
export function useWidgetLook(): WidgetLook {
  return useContext(WidgetLookContext);
}
