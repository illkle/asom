import { expect, it, vi } from 'vitest';
import { filePathsToTree } from './filePathsToTree';

vi.mock('@tauri-apps/api', () => ({ path: { sep: () => '/' } }));

it('uses each folder’s own path and schema when a child arrives first', () => {
  const tree = filePathsToTree({
    folders: [
      {
        path: 'media/books',
        name: 'books',
        has_schema: true,
        own_schema: true,
        schema_file_path: 'media/books/.asom/schema.yaml',
      },
      { path: 'media', name: 'media', has_schema: false, own_schema: false, schema_file_path: '' },
    ],
  });
  expect(tree[0]).toMatchObject({ rawPath: 'media', ownSchema: false });
  expect(tree[0]?.children[0]).toMatchObject({ rawPath: 'media/books', ownSchema: true });
});
