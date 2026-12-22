// based on https://github.com/alexgorbatchev/file-paths-to-tree/blob/master/src/index.ts
import { path } from '@tauri-apps/api';
import type { FolderListGetResult } from 'types';

export type FolderNode = {
  name: string;
  path: string;
  rawPath: string;
  children: FolderNode[];
  parent: FolderNode | null;
  hasSchema: boolean;
  ownSchema: boolean;
  schemaFilePath?: string;
};

/**
 * Takes a list of file path strings and turns it into a `Node[]`.
 */
export function filePathsToTree(paths: FolderListGetResult) {
  const separator = path.sep();

  // The SQL query does not guarantee that parents precede their children.
  const byPathOnDisk = new Map(paths.folders.map((folder) => [folder.path, folder]));
  const folders = paths.folders.reduce((currentResults, currentFolder) => {
    // Ignore root
    if (currentFolder.path === '') {
      return currentResults;
    }

    const pathParts = currentFolder.path.split(separator);
    const byPath: Record<string, FolderNode> = {};

    pathParts.reduce((nodes, name, index, arr) => {
      let node: FolderNode | undefined = nodes.find((node) => node.name === name);
      const path = arr.slice(0, index + 1).join(separator);
      const parentPath = arr.slice(0, index).join(separator);

      if (!node) {
        const folder = byPathOnDisk.get(path);
        node = {
          name,
          path,
          rawPath: path,
          parent: byPath[parentPath] ?? null,
          children: [],
          hasSchema: folder?.has_schema ?? false,
          ownSchema: folder?.own_schema ?? false,
          schemaFilePath: folder?.schema_file_path,
        };

        nodes.push(node);
      }

      byPath[path] = node;

      return node.children;
    }, currentResults);

    return currentResults;
  }, [] as FolderNode[]);

  return sortTree(folders);
}

const sortTree = (tree: FolderNode[]) => {
  const c: FolderNode[] = tree.map((node) => {
    return {
      ...node,
      children: sortTree(node.children),
    };
  });
  return c.sort((a, b) => a.name.localeCompare(b.name));
};

export const dropIfSingleFolder = (tree: FolderNode[]) => {
  if (tree.length === 1) {
    return tree[0]?.children ?? [];
  }
  return tree;
};
