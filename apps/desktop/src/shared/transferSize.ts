import { currentLocale } from "../i18n";

/** What is already done, in MB or GB, and how far it is. An estimated total only gives the percentage. */
export function transferSize(completed: number, total?: number | null, estimated = false): string {
  const measured = total != null && total > 0;
  const percent = measured ? ` · ${Math.min(100, Math.floor(completed / total * 100))}%` : "";
  const known = measured && !estimated;
  const bytes = known ? total : completed;
  // From 10 GB on, megabytes are hard to read.
  const [unit, size] = bytes < 1e10 ? ["MB", 1e6] as const : ["GB", 1e9] as const;
  const digits = bytes / size < 100 ? 1 : 0;
  const format = new Intl.NumberFormat(currentLocale(), {
    minimumFractionDigits: digits, maximumFractionDigits: digits,
  });
  const received = format.format((known ? Math.min(completed, total) : completed) / size);
  return (known ? `${received} / ${format.format(total / size)} ${unit}` : `${received} ${unit}`) + percent;
}
