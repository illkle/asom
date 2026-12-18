import { marked } from 'marked';
import type { ShallowRef } from 'vue';

import { ListKit } from '@tiptap/extension-list';
import { TableKit } from '@tiptap/extension-table';

import { Markdown } from '@tiptap/markdown';
import StarterKit from '@tiptap/starter-kit';

import { Editor } from '@tiptap/vue-3';

export const tiptapExtensions = [
  StarterKit.configure({
    listItem: false,
    listKeymap: false,
    bulletList: false,
    orderedList: false,
  }),
  Markdown,
  ListKit,
  TableKit.configure({
    table: { resizable: true },
  }),
];

// These constructs lose content or change meaning when serialized by our Tiptap extensions.
function needsMarkdownSource(markdown: string) {
  if (!markdown.includes('[') && !markdown.includes('<')) return false;

  const tokens = marked.lexer(markdown);
  let unsupported = false;
  marked.walkTokens(tokens, (token) => {
    if (
      token.type === 'image' ||
      token.type === 'html' ||
      token.type === 'def' ||
      (token.type === 'text' && /\[\[[^\]\n]+\]\]/.test(token.raw))
    ) {
      unsupported = true;
    }
  });
  return unsupported;
}

export const useTipTap = ({
  editorTemplateRef,
  onChange,
}: {
  editorTemplateRef: Readonly<ShallowRef<HTMLDivElement | null>>;
  onChange: () => void;
}) => {
  const editor = ref<Editor | null>(null);

  const sourceMode = ref(false);
  // Keep the original text until the user actually edits the document. Even a
  // metadata-only save would otherwise normalize whitespace and Markdown syntax.
  let originalMarkdown: string | null = '';

  const getEditorState = () => originalMarkdown ?? editor.value?.getMarkdown();

  const mountEditor = (element: HTMLDivElement) => {
    const content = getEditorState() ?? '';
    editor.value?.destroy();
    editor.value = new Editor({
      element,
      extensions: tiptapExtensions,
      content,
      contentType: 'markdown',
      onUpdate: () => {
        originalMarkdown = null;
        onChange();
      },
    });
  };

  watch(editorTemplateRef, (element) => {
    if (element && !sourceMode.value) mountEditor(element);
  });

  const createOrUpdateEditor = (value: string) => {
    originalMarkdown = value;
    sourceMode.value = needsMarkdownSource(value);
    if (sourceMode.value) {
      editor.value?.destroy();
      editor.value = null;
    } else if (editor.value) {
      editor.value.commands.setContent(value, { emitUpdate: false, contentType: 'markdown' });
    } else if (editorTemplateRef.value) {
      mountEditor(editorTemplateRef.value);
    }
  };

  return { editor, sourceMode, getEditorState, createOrUpdateEditor };
};
