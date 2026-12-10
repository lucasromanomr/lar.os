// Upload queue: one file at a time, in order. Pure reducer; the hook does the network part.

export type UploadStatus = "queued" | "uploading" | "conflict" | "done" | "failed" | "cancelled";

export type UploadTask = {
  id: number;
  file: File;
  dir: string;
  status: UploadStatus;
  sentBytes: number;
  overwrite: boolean;
  /** The connection dropped and a new try is waiting (large files only). */
  retrying?: boolean;
};

export type UploadAction =
  | { type: "add"; files: readonly File[]; dir: string; firstId: number }
  | { type: "start" | "done" | "failed" | "conflict" | "cancel"; id: number }
  | { type: "progress"; id: number; sentBytes: number }
  | { type: "retrying"; id: number }
  | { type: "resolve"; id: number; overwrite: boolean }
  | { type: "clear" };

const FINISHED: ReadonlySet<UploadStatus> = new Set(["done", "failed", "cancelled"]);

export function isFinished(task: UploadTask): boolean {
  return FINISHED.has(task.status);
}

function patch(tasks: UploadTask[], id: number, change: Partial<UploadTask>): UploadTask[] {
  return tasks.map((task) => (task.id === id ? { ...task, ...change } : task));
}

export function uploadsReducer(tasks: UploadTask[], action: UploadAction): UploadTask[] {
  switch (action.type) {
    case "add":
      return [
        ...tasks,
        ...action.files.map((file, i): UploadTask => ({ id: action.firstId + i, file, dir: action.dir, status: "queued", sentBytes: 0, overwrite: false })),
      ];
    case "start":
      return patch(tasks, action.id, { status: "uploading", sentBytes: 0 });
    case "progress":
      return patch(tasks, action.id, { sentBytes: action.sentBytes, retrying: false });
    case "retrying":
      return patch(tasks, action.id, { retrying: true });
    case "done":
      return tasks.map((t) => (t.id === action.id ? { ...t, status: "done", sentBytes: t.file.size } : t));
    case "failed":
    case "conflict":
      return patch(tasks, action.id, { status: action.type });
    case "cancel":
      return tasks.map((t) => (t.id === action.id && !isFinished(t) ? { ...t, status: "cancelled" } : t));
    case "resolve":
      return patch(tasks, action.id, action.overwrite ? { status: "queued", overwrite: true } : { status: "cancelled" });
    case "clear":
      return tasks.filter((t) => !isFinished(t));
  }
}

/** The task to send next, or none while one is still uploading. */
export function nextUpload(tasks: readonly UploadTask[]): UploadTask | undefined {
  if (tasks.some((t) => t.status === "uploading")) return undefined;
  return tasks.find((t) => t.status === "queued");
}

/** Overall progress of the unfinished batch, 0..100. */
export function batchPercent(tasks: readonly UploadTask[]): number {
  const total = tasks.reduce((sum, t) => sum + t.file.size, 0);
  if (total === 0) return tasks.every(isFinished) ? 100 : 0;
  const sent = tasks.reduce((sum, t) => sum + (t.status === "done" ? t.file.size : t.sentBytes), 0);
  return (sent / total) * 100;
}
