import { invoke } from '@tauri-apps/api/core';

export type LinkApplication = 'system' | 'obsidian' | 'vsCode' | { custom: string };
export type LinkOptions = Record<
  'inLibrary' | 'suggest' | 'images' | 'pdf' | 'audio' | 'video',
  boolean
>;
export interface LinkSettings {
  folders: string[];
  markdown: LinkApplication;
  attachments: LinkApplication;
  options: LinkOptions;
}

type Change =
  | { type: 'addFolder' | 'refresh' }
  | { type: 'removeFolder'; path: string }
  | { type: 'application'; markdown: boolean; choice: 'system' | 'obsidian' | 'vsCode' | 'pick' }
  | { type: 'options'; options: LinkOptions };

export interface LinkMatch {
  path: string;
  target: string;
}

export const linkSettings = (root: string, change?: Change) =>
  invoke<LinkSettings>('link_settings', { root, change });

export const findLinks = (
  root: string,
  source: string,
  query: string,
  suggest = false,
  vault?: string,
) => invoke<LinkMatch[]>('find_links', { root, source, query, suggest, vault });

export const openLinkFile = (
  root: string,
  path: string,
  fragment: string,
  external: boolean,
  obsidian: boolean,
) => invoke<string | null>('open_link', { root, path, fragment, external, obsidian });
