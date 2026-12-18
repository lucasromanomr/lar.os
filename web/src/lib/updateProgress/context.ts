import { createContext, useContext } from "react";
import type { UpdateOutcomeDto } from "@/api/generated/UpdateOutcomeDto";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";

type UpdateProgressActions = {
  hasAttempt: boolean;
  startedAt?: string;
  outcome?: UpdateOutcomeDto;
  open: boolean;
  running: boolean;
  show: () => void;
  follow: (request: Promise<UpdateStatusDto>) => void;
};

/** Lets Settings and the widget open the same sheet in either shell. */
export const UpdateProgressContext = createContext<UpdateProgressActions | null>(null);

/** Actions for this shell's update sheet, available to administrators. */
export function useUpdateProgressActions() {
  return useContext(UpdateProgressContext);
}
