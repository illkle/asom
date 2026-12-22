import { convertFileSrc } from '@tauri-apps/api/core';
import type { CoreFeature } from 'pickaxe-md/core';
import { images } from 'pickaxe-md/images';
import { internalLinks, parseReference, type Reference } from 'pickaxe-md/internal';
import { onScopeDispose, shallowRef } from 'vue';
import { toast } from 'vue-sonner';
import { findLinks, linkSettings, openLinkFile, type LinkMatch } from '~/api/links';
import { attachmentLinks } from './linkWidgets';

type Destination = { ref: Reference; external: boolean; obsidian: boolean };

export function useFileLinks(
  root: string,
  source: string,
  navigate: (file: string, fragment: string) => void,
) {
  const choices = shallowRef<LinkMatch[]>([]);
  let pending: Destination | undefined;
  let disposed = false;
  onScopeDispose(() => {
    disposed = true;
  });

  function dismiss() {
    choices.value = [];
    pending = undefined;
  }

  async function choose(hit: LinkMatch) {
    if (!pending || disposed) return;
    const { ref, external, obsidian } = pending;
    dismiss();
    const fragment =
      ref.headings.map((h) => '#' + h).join('') + (ref.block ? '#^' + ref.block : '');
    try {
      const file = await openLinkFile(root, hit.path, fragment, external, obsidian);
      if (file && !disposed) navigate(file, fragment);
    } catch (e) {
      toast.error('Could not open file', { description: String(e) });
    }
  }

  async function open(ref: Reference, external = false, obsidian = false, vault?: string) {
    if (!ref.path && !external) {
      toast.error('Heading or block not found.');
      return;
    }
    const destination = { ref, external, obsidian };
    pending = destination;
    try {
      const path = ref.path || './' + source.split(/[/\\]/).pop();
      const matches = await findLinks(root, source, path, false, vault);
      if (disposed || destination !== pending) return;
      if (!matches.length) {
        dismiss();
        toast.error('File not found', {
          description: 'Check the path or add a folder in Links & attachments.',
        });
      } else if (matches.length === 1) await choose(matches[0]!);
      else choices.value = matches;
    } catch (e) {
      toast.error('Could not look up file', { description: String(e) });
    }
  }

  async function asset(target: string, signal: AbortSignal) {
    if (signal.aborted || disposed) return;
    const hits = await findLinks(root, source, target);
    if (signal.aborted || disposed || hits.length !== 1) return;
    // A lookup for "cover.jpg" can also find a note called "cover.jpg.md".
    const extension = target.slice(target.lastIndexOf('.')).toLowerCase();
    const path = hits[0]!.path;
    if (path.toLowerCase().endsWith(extension)) return convertFileSrc(path);
  }

  async function features(): Promise<CoreFeature[]> {
    const { options } = await linkSettings(root);
    const links = internalLinks({
      open: (ref) => void open(ref),
      suggest: options.suggest
        ? async (query, signal) => {
            if (signal.aborted || /[#^|]/.test(query)) return [];
            const hits = await findLinks(root, source, query, true);
            return signal.aborted ? [] : hits.map(({ target, path }) => ({ target, detail: path }));
          }
        : undefined,
    });
    const widgets = attachmentLinks(
      options,
      asset,
      (target, obsidian, vault) => void open(parseReference(target), true, obsidian, vault),
    );
    const features: CoreFeature[] = [links, widgets];
    if (options.images)
      features.push(
        images((target, signal) => {
          try {
            target = decodeURIComponent(target);
          } catch {
            return;
          }
          if (!/\.(?:png|jpe?g|gif|webp|bmp|avif|svg)$/i.test(target)) return;
          return asset(target, signal);
        }),
      );
    return features;
  }
  return { features, choices, choose, dismiss };
}
