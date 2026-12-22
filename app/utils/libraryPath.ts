export function isWithinPath(path: string, parent: string) {
  return path === parent || path.startsWith(parent + '/') || path.startsWith(parent + '\\');
}
