<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { DesktopApi, DesktopState, FormatProfile, PasteTools } from '../lib/ipc';

const props = defineProps<{ state: DesktopState; api: DesktopApi; disabled: boolean }>();
const emit = defineEmits<{ save: [tools: PasteTools] }>();
const tools = computed<PasteTools>(
  () =>
    props.state.config.tools ?? { shortcuts: false, history: false, profiles: {}, appProfiles: {} },
);
const app = computed(() => props.state.activeApp);
const mac = /Mac/i.test(navigator.platform);
const fields = [
  ['cleanup', 'Clean up Markdown'],
  ['plainHeadings', 'Plain headings'],
  ['linkLabels', 'Link labels only'],
  ['tableRows', 'Tables as lists'],
  ['dashes', 'Dash bullets in text'],
  ['compact', 'Compact text spacing'],
] as const;
const name = ref('');
const style = ref<FormatProfile>({});
const selected = ref('');
const invalid = computed(
  () =>
    !name.value.trim() ||
    ['default', '__proto__', 'constructor', 'prototype'].includes(name.value.trim()) ||
    (name.value.trim() !== selected.value &&
      Object.hasOwn(tools.value.profiles, name.value.trim())),
);
function edit(value: string) {
  selected.value = value;
  name.value = value;
  style.value = { ...tools.value.profiles[value] };
}
function saveProfile() {
  if (invalid.value) return;
  const key = name.value.trim();
  const profiles = { ...tools.value.profiles, [key]: { ...style.value } };
  const appProfiles = { ...tools.value.appProfiles };
  if (selected.value && key !== selected.value) {
    delete profiles[selected.value];
    for (const id in appProfiles) if (appProfiles[id] === selected.value) appProfiles[id] = key;
  }
  emit('save', { ...tools.value, profiles, appProfiles });
  selected.value = key;
}
function removeProfile() {
  const profiles = { ...tools.value.profiles };
  delete profiles[selected.value];
  const appProfiles = Object.fromEntries(
    Object.entries(tools.value.appProfiles).filter(([, key]) => key !== selected.value),
  );
  emit('save', { ...tools.value, profiles, appProfiles });
  edit('');
}
function assign(key: string) {
  if (!app.value) return;
  const appProfiles = { ...tools.value.appProfiles };
  if (key) appProfiles[app.value.id] = key;
  else delete appProfiles[app.value.id];
  emit('save', { ...tools.value, appProfiles });
}

const query = ref('');
const open = ref(false);
const recent = ref<[number, string][]>([]);
const error = ref('');
let version = 0;
watch([query, open, () => tools.value.history], ([search, expanded, enabled], _, onCleanup) => {
  recent.value = [];
  if (!expanded || !enabled) return;
  const load = async () => {
    const id = ++version;
    try {
      const items = await props.api.history(search);
      if (version === id) recent.value = items;
    } catch (cause) {
      if (version === id) error.value = String(cause);
    }
  };
  const timer = window.setTimeout(load, 100);
  const expiry = window.setInterval(load, 60_000);
  onCleanup(() => {
    version++;
    window.clearTimeout(timer);
    window.clearInterval(expiry);
  });
});
async function useItem(id?: number) {
  error.value = '';
  try {
    if (id != null) await props.api.useHistory(id);
    else {
      version++;
      await props.api.clearHistory();
      recent.value = [];
      query.value = '';
    }
  } catch (cause) {
    error.value = String(cause);
  }
}
</script>

<template>
  <fieldset :disabled="disabled">
    <legend>Formatting profiles</legend>
    <label v-if="app && Object.keys(tools.profiles).length">
      Style for {{ app.name }}
      <select
        :value="tools.appProfiles[app.id] ?? ''"
        @change="assign(($event.target as HTMLSelectElement).value)"
      >
        <option value="">Original formatting</option>
        <option v-for="(_, key) in tools.profiles" :key="key" :value="key">{{ key }}</option>
      </select>
    </label>
    <details class="tool-settings">
      <summary>Manage profiles</summary>
      <div class="settings-actions">
        <select
          v-if="Object.keys(tools.profiles).length"
          aria-label="Edit profile"
          :value="selected"
          @change="edit(($event.target as HTMLSelectElement).value)"
        >
          <option value="">New profile</option>
          <option v-for="(_, key) in tools.profiles" :key="key" :value="key">{{ key }}</option>
        </select>
        <input v-model="name" placeholder="Profile name" aria-label="Profile name" maxlength="48" />
      </div>
      <div class="format-toggles">
        <label v-for="[key, label] in fields" :key="key"
          ><input v-model="style[key]" type="checkbox" />{{ label }}</label
        >
      </div>
      <p>
        Cleanup unwraps a single Markdown fence and repairs pasted bullet lists. Spacing and dashes
        apply to text and chat formats.
      </p>
      <div class="settings-actions">
        <button type="button" class="button primary" :disabled="invalid" @click="saveProfile">
          Save profile
        </button>
        <button v-if="selected" class="button" type="button" @click="removeProfile">
          Delete profile
        </button>
      </div>
    </details>
  </fieldset>
  <fieldset :disabled="disabled">
    <legend>Paste tools</legend>
    <template v-if="state.capabilities.globalShortcuts === 'direct'">
      <label
        ><input
          type="checkbox"
          :checked="tools.shortcuts"
          @click.prevent="emit('save', { ...tools, shortcuts: !tools.shortcuts })"
        />Enable extra shortcuts</label
      >
      <p v-if="mac">
        Hold ⌃⌘ and press V for Smart Paste, S for Copy Selection, R for Fix Last Paste, M for
        Markdown or N for the next part.
      </p>
      <p v-else>
        Hold Ctrl + Alt + Shift and press R for Fix Last Paste, M for Markdown or N for the next
        part.
      </p>
      <p v-if="mac">
        Smart Paste and Copy Selection use macOS Accessibility. Fix Last Paste reopens your last
        source for copying.
      </p>
    </template>
    <label
      ><input
        type="checkbox"
        :checked="tools.history"
        @click.prevent="emit('save', { ...tools, history: !tools.history })"
      />Keep recent copies in memory</label
    >
    <p>
      Up to 10 sources converted by copied.md in the past hour. Cleared when you quit or turn this
      off.
    </p>
    <details
      v-if="tools.history"
      class="tool-settings"
      @toggle="open = ($event.target as HTMLDetailsElement).open"
    >
      <summary>Recent copies</summary>
      <div class="settings-actions">
        <input
          v-model="query"
          type="search"
          aria-label="Search recent copies"
          placeholder="Search recent copies"
        />
        <button type="button" class="button" @click="useItem()">Clear history</button>
      </div>
      <p v-if="error" role="alert" class="warning">{{ error }}</p>
      <p v-else-if="!recent.length">No matching copies</p>
      <button
        v-for="[id, text] in recent"
        :key="id"
        type="button"
        class="recent-copy"
        @click="useItem(id)"
      >
        {{ text }}
      </button>
    </details>
  </fieldset>
</template>
