import { EditorState, type ChangeSet } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { path } from '@tauri-apps/api';
import { convertFileSrc } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { callouts, insertCallout } from 'pickaxe-md/callouts';
import { codeBlocks } from 'pickaxe-md/code';
import { editorMenu } from 'pickaxe-md/context-menu';
import { core, previewMode } from 'pickaxe-md/core';
import { folding } from 'pickaxe-md/folding';
import { footnotes, insertFootnote } from 'pickaxe-md/footnotes';
import { images } from 'pickaxe-md/images';
import { internalLinks } from 'pickaxe-md/internal';
import { insertTable, tables } from 'pickaxe-md/tables';
import { shallowRef, watch, type ShallowRef } from 'vue';
import { toast } from 'vue-sonner';

const insert = { table: insertTable, callout: insertCallout, footnote: insertFootnote };

function openLink(url: string) {
  // Match the desktop app's opener capability. Never interpret note text as a file path.
  if (!/^https:\/\//i.test(url)) {
    toast.error('Only HTTPS links can be opened in the browser.');
    return;
  }
  openUrl(url).catch(() => toast.error('Could not open link.'));
}

export function useMarkdownEditor(
  container: Readonly<ShallowRef<HTMLDivElement | null>>,
  onChange: () => void,
  rootPath: Readonly<ShallowRef<string>>,
) {
  const view = shallowRef<EditorView>();
  const state = shallowRef<EditorState>();
  let original: string | undefined;
  let lineBreak = '\n';
  let mixedBreaks: string[] | undefined;

  // CodeMirror represents every line break as one position. For mixed files keep
  // separators outside edited ranges instead of rewriting the entire document.
  function updateBreaks(changes: ChangeSet, before: EditorState) {
    if (!mixedBreaks) return;
    let separators = mixedBreaks;
    let offset = 0;
    changes.iterChanges((from, to, _newFrom, _newTo, text) => {
      const first = before.doc.lineAt(from).number;
      const removed = before.doc.lineAt(to).number - first;
      const added = text.lines - 1;
      if (added === removed) return;
      const at = first - 1 + offset;
      const previous = separators.slice(at, at + removed);
      separators = separators.slice(0, at).concat(
        Array.from({ length: added }, (_, i) => previous[i] ?? lineBreak),
        separators.slice(at + removed),
      );
      offset += added - removed;
    });
    mixedBreaks = separators;
  }

  // Only serve image filenames from asom's attachment directory.
  const attachments = images((target) => {
    let name: string;
    try {
      name = decodeURIComponent(target).replace(/^(?:\.\/)?\.assets\//, '');
    } catch {
      return;
    }
    if (!/^[^/\\:%?#]+\.(?:png|jpe?g|gif|webp|bmp|avif)$/i.test(name)) return;
    return convertFileSrc([rootPath.value, '.assets', name].join(path.sep()));
  });

  // Keep the text available for a pending save even when the editor DOM is gone.
  function read() {
    if (original !== undefined) return original;
    const doc = state.value?.doc;
    if (!mixedBreaks) return doc?.sliceString(0, undefined, lineBreak);
    let index = 0;
    return doc?.toString().replace(/\n/g, () => mixedBreaks?.[index++] ?? lineBreak);
  }

  function load(markdown: string) {
    if (markdown === read()) return;
    original = markdown;
    const breaks = markdown.match(/\r\n|\n|\r/g);
    lineBreak = breaks?.[0] ?? '\n';
    mixedBreaks = breaks?.some((separator) => separator !== lineBreak) ? breaks : undefined;
    state.value = EditorState.create({
      doc: markdown,
      extensions: [
        core({
          mode: state.value ? previewMode(state.value) : 'live',
          readableLineLength: 0,
          features: [tables, codeBlocks, footnotes, attachments, internalLinks()],
          onOpenLink: openLink,
        }),
        callouts,
        folding,
        editorMenu({ insert }),
        EditorView.contentAttributes.of({ 'aria-label': 'Markdown' }),
        EditorView.updateListener.of((update) => {
          state.value = update.state;
          if (update.docChanged) {
            updateBreaks(update.changes, update.startState);
            original = undefined;
            onChange();
          }
        }),
      ],
    });
    view.value?.setState(state.value);
  }

  // The query may finish either before or after Vue creates the host element.
  watch(
    () => (state.value ? container.value : null),
    (parent, _, onCleanup) => {
      if (!parent) return;
      const editor = new EditorView({ parent, state: state.value });
      view.value = editor;
      onCleanup(() => {
        editor.destroy();
        view.value = undefined;
      });
    },
    { flush: 'post', immediate: true },
  );

  return { view, state, load, read, insert };
}
