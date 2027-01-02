/** The name of a file or a folder, without where it is. Windows uses the other bar. */
export function nameInPath(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}
