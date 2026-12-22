import { Decoration, WidgetType, type EditorView } from '@codemirror/view';
import type { CoreFeature } from 'pickaxe-md/core';
import type { ImageResolver } from 'pickaxe-md/images';
import { h, render } from 'vue';
import type { LinkOptions } from '~/api/links';
import AudioAttachment from '~/components/Views/Editor/AudioAttachment.vue';

type Open = (target: string, obsidian: boolean, vault?: string) => void;
type Media = 'audio' | 'video' | 'pdf';
const raster = /\.(?:png|jpe?g|gif|webp|bmp|avif|svg)$/i;

function mediaKind(path: string): Media | undefined {
  if (/\.pdf$/i.test(path)) return 'pdf';
  if (/\.(mp3|wav|flac|ogg|m4a|aac|opus)$/i.test(path)) return 'audio';
  if (/\.(mp4|mov|webm|m4v|mkv)$/i.test(path)) return 'video';
}

// Markdown embeds deliberately have no preview request. A click uses the same
// external opener as other attachments, including any heading or block suffix.
class Attachment extends WidgetType {
  constructor(
    readonly target: string,
    readonly label: string,
    readonly kind: Media | undefined,
    readonly resolve: ImageResolver,
    readonly open: Open,
    readonly obsidian: boolean,
    readonly vault?: string,
  ) {
    super();
  }
  private controller?: AbortController;
  override eq(other: Attachment) {
    return (
      this.target === other.target &&
      this.label === other.label &&
      this.kind === other.kind &&
      this.obsidian === other.obsidian &&
      this.vault === other.vault
    );
  }
  toDOM(view: EditorView) {
    const doc = view.dom.ownerDocument;
    const container = doc.createElement('span');
    container.className = 'asom-attachment';
    const button = doc.createElement('button');
    button.type = 'button';
    button.className = 'asom-file-link';
    button.title = 'Open ' + this.target;
    button.textContent = this.label;
    button.addEventListener('click', () => this.open(this.target, this.obsidian, this.vault));
    container.append(button);
    const kind = this.kind;
    if (kind) {
      const path = this.target.split('#')[0]!;
      const { signal } = (this.controller = new AbortController());
      Promise.resolve(this.resolve(path, signal))
        .then((src) => {
          if (!src || signal.aborted) return;
          if (kind === 'audio') {
            container.classList.add('asom-audio');
            button.remove();
            render(
              h(AudioAttachment, {
                src,
                label: this.label,
                target: this.target,
                onOpen: () => this.open(this.target, this.obsidian, this.vault),
              }),
              container,
            );
            view.requestMeasure();
            return;
          }
          const el = doc.createElement(kind === 'pdf' ? 'iframe' : kind);
          if (el instanceof HTMLIFrameElement) {
            el.title = this.label;
            el.setAttribute('sandbox', '');
            el.loading = 'lazy';
          } else {
            el.controls = true;
            el.preload = 'metadata';
          }
          const page = kind === 'pdf' && /#page=\d+$/.exec(this.target);
          el.src = page ? src + page[0] : src;
          container.append(el);
          view.requestMeasure();
        })
        .catch(() => {
          button.title = 'Preview unavailable. Open ' + this.target;
        });
    }
    return container;
  }
  override destroy(dom: HTMLElement) {
    this.controller?.abort();
    if (dom.classList.contains('asom-audio')) render(null, dom);
    dom.querySelector('video')?.removeAttribute('src');
  }
}

function embed(text: string) {
  const wiki = /^!\[\[([^\]\n|]+)(?:\|([^\]\n]*))?\]\]/.exec(text);
  if (wiki) return { raw: wiki[0], target: wiki[1]!, label: wiki[2] };
  const md =
    /^!\[([^\]\n]*)\]\((?:<([^>\n]+)>|([^\s()]+))(?:[ \t]+(?:"[^"\n]*"|'[^'\n]*'))?\)/.exec(text);
  if (!md) return;
  try {
    return { raw: md[0], target: decodeURIComponent(md[2] ?? md[3]!), label: md[1] };
  } catch {
    return;
  }
}

// Accept only an open action. Turn its destination back into a file lookup,
// never pass arbitrary protocol commands from a note to the OS.
function obsidianTarget(raw: string) {
  raw = raw.replace(/^<|>$/g, '');
  if (!/^obsidian:\/\/open\?/i.test(raw)) return;
  const query = new URLSearchParams(raw.slice(raw.indexOf('?') + 1));
  const path = query.get('path');
  return {
    target: path || query.get('file'),
    vault: path ? undefined : query.get('vault') || undefined,
  };
}

export function attachmentLinks(
  options: LinkOptions,
  resolve: ImageResolver,
  open: Open,
): CoreFeature {
  return {
    reveal: 'span',
    syntax: {
      defineNodes: ['AsomAttachment', 'ObsidianUri'],
      parseInline: [
        {
          name: 'AsomAttachment',
          before: 'Image',
          parse(cx, ch, pos) {
            if (ch === 33 && cx.char(pos + 1) === 91) {
              const link = embed(cx.text.slice(pos - cx.offset));
              if (!link || (options.images && raster.test(link.target))) return -1;
              return cx.addElement(cx.elt('AsomAttachment', pos, pos + link.raw.length));
            }
            if (ch === 111 && cx.char(pos + 1) === 98) {
              const match = /^obsidian:\/\/open\?[^\s<>\])]+/i.exec(cx.text.slice(pos - cx.offset));
              if (match) return cx.addElement(cx.elt('ObsidianUri', pos, pos + match[0].length));
            }
            return -1;
          },
        },
      ],
    },
    decorate(node, state, ranges) {
      const { name, from, to } = node;
      if (
        name !== 'AsomAttachment' &&
        name !== 'Link' &&
        name !== 'ObsidianUri' &&
        name !== 'Autolink'
      )
        return;
      if (state.doc.lineAt(from).to < to) return;
      const raw = state.sliceDoc(from, to);
      const attachment = name === 'AsomAttachment' ? embed(raw) : undefined;
      const url = node.node.getChild('URL');
      const deepLink = obsidianTarget(url ? state.sliceDoc(url.from, url.to) : raw);
      const target = attachment?.target ?? deepLink?.target;
      if (!target) return;
      const alias = attachment?.label;
      const label =
        (raster.test(target) && /^\d+(x\d+)?$/.test(alias ?? '') ? target : alias) ||
        (name === 'Link' ? raw.slice(1, raw.indexOf(']')) : '') ||
        target;
      const media = attachment ? mediaKind(target.split('#')[0]!) : undefined;
      const widget = new Attachment(
        target,
        label,
        media && options[media] ? media : undefined,
        resolve,
        open,
        !!deepLink,
        deepLink?.vault,
      );
      ranges.push(Decoration.replace({ widget }).range(from, to));
    },
  };
}
