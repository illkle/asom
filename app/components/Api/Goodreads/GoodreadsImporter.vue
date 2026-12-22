<template>
  <PageTemplate tab-title="Goodreads importer" :data-pending="usableSchemas.query.isPending.value">
    <template #title>Goodreads importer</template>
    <div class="mt-2">
      <h3 class="font-serif text-xl">Source</h3>

      <div class="text-sm opacity-50">
        <ol class="list-decimal pl-4">
          <li>Login into Goodreads on the web</li>
          <li>Open «My Boooks» section</li>
          <li>Click «Print» in the top right corner</li>
          <li>Increase «per page» value to maximum(100) in the bottom left corner.</li>
          <li>Right click anywhere on the page and select «Save as».</li>
          <li>Save each page as a separate file somewhere on your computer</li>
        </ol>
      </div>

      <input type="file" id="file-input" class="opacity-0" @change="handleFileChange" />

      <Button variant="outline" size="lg" class="w-full" as-child>
        <label for="file-input" :data-empty="selectedFileInfo.fileName === ''" class="">
          <template v-if="selectedFileInfo.fileName">
            {{ selectedFileInfo.fileName }}
          </template>
          <template v-else> Select saved file </template>
        </label>
      </Button>
    </div>

    <div class="mt-6">
      <h3 class="font-serif text-xl">Destination</h3>

      <div class="mt-2 items-center flex flex-col rounded-md overflow-hidden">
        <DropdownMenu>
          <DropdownMenuTrigger as-child>
            <Button variant="outline" class="w-full">
              <template v-if="selectedSchemaIndex !== null">
                Schema: {{ schemasArray[selectedSchemaIndex]![1].name }}
              </template>
              <template v-else> Select schema </template>

              <ChevronDown class="w-4 h-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            <DropdownMenuItem
              v-for="([schemaPath, schema], index) in schemasArray"
              :key="schemaPath"
              @click="selectedSchemaIndex = index"
            >
              {{ schema.name }}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <MappingSelector
          v-if="currentSchema"
          :api-schema="goodreadsApiSchema"
          :schema="currentSchema"
          :mapping="mappings"
          class="mt-4 bg-accent/10 rounded-md border border-border"
          @setByKey="
            (key, mapping) => {
              mappings[key] = mapping;
            }
          "
          @deleteByKey="
            (key) => {
              delete mappings[key];
            }
          "
          @updateModeByKey="
            (key, v) => {
              mappings[key]!.mode = v;
            }
          "
        />
      </div>
    </div>

    <div
      class="mt-6"
      :class="{
        'opacity-50 cursor-not-allowed':
          books.length === 0 || !currentSchemaPath || !selectedFileInfo.fileName,
      }"
    >
      <h3 class="font-serif text-xl">Import</h3>

      <div
        v-if="books.length > 0"
        class="max-h-64 overflow-y-auto scrollbarMod border rounded-md text-xs text-muted-foreground"
      >
        <ol>
          <li v-for="book in books" :key="book.title" class="p-1 odd:bg-accent/20">
            {{ book.title }}
          </li>
        </ol>
      </div>
      <Button
        @click="importMutation.mutate"
        variant="outline"
        :disabled="books.length === 0"
        class="mt-2 w-full"
      >
        <template v-if="importMutation.status.value === 'success'">
          <Check class="w-4 h-4" />
          Import done
        </template>
        <template v-else-if="importMutation.error.value">
          <XIcon class="w-4 h-4" />
          Import failed:
        </template>
        <template v-else> Import {{ books.length }} books </template>
      </Button>
      <div v-if="importMutation.error.value" class="mt-2 text-red-500 text-xs">
        {{ importMutation.error.value.toString() }}
      </div>
    </div>
  </PageTemplate>
</template>

<script setup lang="ts">
import { Check, ChevronDown, XIcon } from '@lucide/vue';
import { path } from '@tauri-apps/api';
import { mkdir } from '@tauri-apps/plugin-fs';
import { format } from 'date-fns';
import { c_save_file } from '~/api/tauriActions';
import {
  extractDataFromGoodreadsHTML,
  goodreadsApiSchema,
  type GoodreadsParsedBook,
} from '~/components/Api/Goodreads/goodreadsHTMLParser';
import MappingSelector from '~/components/Api/common/MappingSelector.vue';
import PageTemplate from '~/components/Views/Schema/common/PageTemplate.vue';
import { useRootPathInjectSafe } from '~/composables/data/providers';
import type { AttrValue, RecordFromDb } from '~/types';
import type { ApiToSchemaMapping } from '../base';

const usableSchemas = useUsableSchemas();
const schemasArray = computed(() => usableSchemas.schemasArray.value);

watch(
  schemasArray,
  (newVal) => {
    if (newVal.length === 0) return;

    const bookSchema = newVal.findIndex((v) => {
      return v[1].name.toLowerCase().includes('book');
    });

    if (bookSchema === -1) return;

    nextTick(() => {
      selectedSchemaIndex.value = bookSchema;
    });
  },
  { immediate: true },
);

const books = ref<GoodreadsParsedBook[]>([]);

const selectedSchemaIndex = ref<number | null>(null);

const mappings = ref<ApiToSchemaMapping>({});

const currentSchema = computed(() => {
  if (selectedSchemaIndex.value === null) return null;
  return schemasArray.value[selectedSchemaIndex.value]![1];
});

const currentSchemaPath = computed(() => {
  if (selectedSchemaIndex.value === null) return null;
  return schemasArray.value[selectedSchemaIndex.value]![0];
});

const selectedFileInfo = ref({ fileName: '', bookCount: 0 });

const handleFileChange = async (event: Event) => {
  const file = (event.target as HTMLInputElement).files?.[0];

  if (!file) return;

  selectedFileInfo.value.fileName = file.name;
  importMutation.reset();
  const result = await extractDataFromGoodreadsHTML(event);
  if (!result) return;
  books.value = result;
  selectedFileInfo.value.bookCount = result.length;
};

const rootPath = useRootPathInjectSafe();

const importMutation = useMutation({
  mutation: async () => {
    if (!currentSchemaPath.value || !rootPath.value) return;

    const dirName = 'goodreads-' + format(new Date(), 'yyyy-MM-dd-HH-mm-ss');

    const root = rootPath.value;
    const pathToSave = await path.join(currentSchemaPath.value, dirName);

    await mkdir(await path.join(root, pathToSave), { recursive: true });

    for (const book of books.value) {
      const attrs: Record<string, AttrValue> = {};

      if (mappings.value.author && book.author) {
        attrs[mappings.value.author.schemaName] = {
          type: 'String',
          value: book.author,
        };
      }

      if (mappings.value.title && book.title) {
        attrs[mappings.value.title.schemaName] = {
          type: 'String',
          value: book.title,
        };
      }

      if (mappings.value.isbn && book.isbn) {
        attrs[mappings.value.isbn.schemaName] = {
          type: 'String',
          value: book.isbn ?? null,
        };
      }

      if (mappings.value.year && book.year) {
        attrs[mappings.value.year.schemaName] = {
          type: 'Integer',
          value: book.year ?? null,
        };
      }

      if (mappings.value.rating && book.rating) {
        attrs[mappings.value.rating.schemaName] = {
          type: 'Float',
          value: book.rating,
        };
      }

      if (mappings.value.read && book.read) {
        attrs[mappings.value.read.schemaName] = {
          type: 'DatePairVec',
          value: book.read,
        };
      }

      const name = book.title?.replace(FILENAME_REGEX, '-').trim() || 'Untitled';
      const bookFile: RecordFromDb = {
        path: await path.join(pathToSave, `${name}.md`),
        modified: 0,
        markdown: '',
        attrs,
      };

      await c_save_file({ root, record: bookFile, createNew: true });
    }
  },
});
</script>
