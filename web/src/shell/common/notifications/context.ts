import { createContext, useContext } from "react";
import type { JobDto } from "@/api/appJobs";
import type { NotificationsModel } from "./useNotifications";

type Activity = {
  model: NotificationsModel;
  viewLog: (job: JobDto) => void;
};

export const ActivityContext = createContext<Activity | null>(null);

export function useActivityCenter(): Activity {
  const center = useContext(ActivityContext);
  if (!center) throw new Error("Missing ActivityProvider");
  return center;
}
