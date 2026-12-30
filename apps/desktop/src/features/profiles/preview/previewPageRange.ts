export function previewPage(total: number, offset: number, pageSize: number) {
  const pages = Math.max(1, Math.ceil(total / pageSize));
  const index = Math.min(pages - 1, Math.max(0, Math.floor(offset / pageSize)));
  return { index, pages, first: total ? offset + 1 : 0, last: Math.min(total, offset + pageSize) };
}
