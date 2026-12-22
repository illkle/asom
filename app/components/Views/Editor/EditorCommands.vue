<template>
  <div
    v-if="state"
    role="group"
    aria-label="Markdown editor controls"
    class="@container flex flex-wrap items-center gap-0.5 border-b bg-background py-1.5 text-foreground/75 z-20"
    @mousedown.prevent
  >
    <template v-for="group in groups" :key="group[0].command">
      <div class="flex items-center pr-1 @2xl:pr-3">
        <Button
          v-for="item in group"
          :key="item.command"
          variant="ghost"
          size="sm"
          class="size-7 @2xl:size-8"
          :class="{ 'bg-action/10 text-action': active.has(item.command) }"
          :aria-label="item.label"
          :title="item.label"
          @click="run(item.command)"
        >
          <component :is="item.icon" />
        </Button>
      </div>
    </template>
    <Button
      variant="ghost"
      size="sm"
      class="size-7 @2xl:size-8"
      :disabled="!canUndo"
      title="Undo"
      aria-label="Undo"
      @click="run('undo')"
    >
      <Undo />
    </Button>
    <Button
      variant="ghost"
      size="sm"
      class="size-7 @2xl:size-8"
      :disabled="!canRedo"
      title="Redo"
      aria-label="Redo"
      @click="run('redo')"
    >
      <Redo />
    </Button>
    <Button
      variant="ghost"
      size="sm"
      class="ml-auto @max-2xl:size-7 text-action hover:text-action text-[13px]"
      :aria-pressed="source"
      :title="source ? 'Switch to Live Preview' : 'Edit Markdown source'"
      @click="run('mode')"
    >
      <FileCode v-if="source" />
      <Eye v-else />
      <span class="sr-only @2xl:not-sr-only">{{ source ? 'Source' : 'Live Preview' }}</span>
    </Button>
  </div>
</template>

<script setup lang="ts">
import { redo, redoDepth, undo, undoDepth } from '@codemirror/commands';
import { syntaxTree } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import {
  Bold,
  Code,
  CodeSquare,
  Eye,
  FileCode,
  Heading1,
  Heading2,
  Heading3,
  Italic,
  List,
  ListOrdered,
  Minus,
  Quote,
  Redo,
  Strikethrough,
  Table,
  Undo,
} from '@lucide/vue';
import { runEditorCommand, type EditorCommand } from 'pickaxe-md/context-menu';
import { previewMode, setPreviewMode } from 'pickaxe-md/core';
import type { useMarkdownEditor } from '~/composables/useMarkdownEditor';

const { editor } = defineProps<{ editor: ReturnType<typeof useMarkdownEditor> }>();
const state = computed(() => editor.state.value);
const canUndo = computed(() => state.value && undoDepth(state.value) > 0);
const canRedo = computed(() => state.value && redoDepth(state.value) > 0);
const source = computed(() => state.value && previewMode(state.value) === 'source');

const groups = [
  [
    { command: 'bold', icon: Bold, label: 'Bold' },
    { command: 'italic', icon: Italic, label: 'Italic' },
    { command: 'strikethrough', icon: Strikethrough, label: 'Strikethrough' },
    { command: 'code', icon: Code, label: 'Inline code' },
  ],
  [
    { command: 'heading1', icon: Heading1, label: 'Heading 1' },
    { command: 'heading2', icon: Heading2, label: 'Heading 2' },
    { command: 'heading3', icon: Heading3, label: 'Heading 3' },
  ],
  [
    { command: 'bulletList', icon: List, label: 'Bullet list' },
    { command: 'orderedList', icon: ListOrdered, label: 'Numbered list' },
  ],
  [
    { command: 'quote', icon: Quote, label: 'Blockquote' },
    { command: 'codeBlock', icon: CodeSquare, label: 'Code block' },
    { command: 'divider', icon: Minus, label: 'Horizontal rule' },
    { command: 'table', icon: Table, label: 'Insert table' },
  ],
] as const;

const styles: Record<string, EditorCommand> = {
  StrongEmphasis: 'bold',
  Emphasis: 'italic',
  Strikethrough: 'strikethrough',
  InlineCode: 'code',
  ATXHeading1: 'heading1',
  ATXHeading2: 'heading2',
  ATXHeading3: 'heading3',
  BulletList: 'bulletList',
  OrderedList: 'orderedList',
  Blockquote: 'quote',
  FencedCode: 'codeBlock',
  CodeBlock: 'codeBlock',
  HorizontalRule: 'divider',
};
const active = computed(() => {
  const commands = new Set<EditorCommand>();
  const current = state.value;
  if (current) {
    const { from, empty } = current.selection.main;
    const node = syntaxTree(current).resolveInner(from, empty ? -1 : 1);
    const cursor = node.cursor();
    do {
      const command = styles[cursor.name];
      if (command) commands.add(command);
    } while (cursor.parent());
  }
  return commands;
});

function run(command: EditorCommand | 'undo' | 'redo' | 'mode') {
  const view = editor.view.value;
  if (!view) return;
  if (command === 'mode') {
    view.dispatch({ effects: setPreviewMode.of(source.value ? 'live' : 'source') });
  } else if (command === 'undo') undo(view);
  else if (command === 'redo') redo(view);
  else {
    // When editing a table cell, apply inline formatting inside its nested editor.
    const focused = document.activeElement;
    const nested =
      focused instanceof HTMLElement &&
      view.dom.contains(focused) &&
      EditorView.findFromDOM(focused);
    if (nested && nested !== view) {
      if (['bold', 'italic', 'strikethrough', 'code'].includes(command))
        runEditorCommand(nested, command);
      nested.focus();
      return;
    }
    const removeHeading = command.startsWith('heading') && active.value.has(command);
    runEditorCommand(view, removeHeading ? 'body' : command, editor.insert);
  }
  view.focus();
}
</script>
