/** Files made for other programs, which are turned into a mod. */
export const archiveExtensions = [
  ".zip", ".kh1pcpatch", ".kh2pcpatch", ".compcpatch", ".bbspcpatch", ".dddpcpatch", ".days", ".recoded",
];

/** All the files that can be added as a mod. */
export const modExtensions = [".khmod", ".pak", ...archiveExtensions];

export function hasExtension(path: string, extensions: string[]): boolean {
  const name = path.toLowerCase();
  return extensions.some((extension) => name.endsWith(extension));
}
