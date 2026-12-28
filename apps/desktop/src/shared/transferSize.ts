import { currentLocale } from "../i18n";

/** What a download has received, in megabytes, and how far it is. An estimated total only gives the percentage. */
export function transferSize(completed: number, total?: number | null, estimated = false): string {
  const measured = total != null && total > 0;
  const percent = measured ? ` · ${Math.min(100, Math.floor(completed / total * 100))}%` : "";
  const known = measured && !estimated;
  const largest = (known ? total : completed) / 1e6;
  const digits = largest < 100 ? 1 : 0;
  const format = new Intl.NumberFormat(currentLocale(), {
    minimumFractionDigits: digits, maximumFractionDigits: digits,
  });
  const received = format.format((known ? Math.min(completed, total) : completed) / 1e6);
  return (known ? `${received} / ${format.format(total / 1e6)} MB` : `${received} MB`) + percent;
}
