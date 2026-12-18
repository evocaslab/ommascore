// The report cases of the standard (`golden/report/`), the same files every implementation is tested against.
import type { Report } from "../src";

const files = import.meta.glob<{ name: string; report: unknown }>("../../../golden/report/*.json", {
  eager: true,
  import: "default",
});

// JSON imports are typed with plain strings; `schema.test.ts` and the Rust tests hold these files to the schema.
export const CASES: { file: string; report: Report }[] = Object.entries(files).map(([path, data]) => ({
  file: path.slice(path.lastIndexOf("/") + 1),
  report: data.report as Report,
}));

export function golden(file: string): Report {
  const found = CASES.find((entry) => entry.file === file);
  if (!found) throw new Error(`no golden case ${file}`);
  return found.report;
}
