import type { AppSettingsDto } from "@/api/appJobs";

type Tags = AppSettingsDto["imageTags"];

/** A tag may never name another repository, digest or Compose variable. Blank restores inheritance. */
export function validTag(value: string): boolean {
  return value === "" || /^[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}$/.test(value);
}

/** Apply only edited fields to the latest list. A tag equal to today's default is still an explicit choice. */
export function editTags(settings: Pick<AppSettingsDto, "fileServices" | "imageTags">, edits: ReadonlyMap<string, string>) {
  const saved = new Map(settings.imageTags.map(({ service, tag }) => [service, tag]));
  const values = new Map(saved);
  for (const { service, imageTag } of settings.fileServices) {
    const edit = edits.get(service);
    if (edit === undefined || !imageTag) continue;
    if (edit === "") values.delete(service);
    else values.set(service, edit);
  }
  const imageTags: Tags = Array.from(values, ([service, tag]) => ({ service, tag }));
  const changed = values.size !== saved.size || imageTags.some(({ service, tag }) => saved.get(service) !== tag);
  return { values, imageTags, changed, valid: imageTags.every(({ tag }) => validTag(tag)) };
}
