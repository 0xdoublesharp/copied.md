<script setup lang="ts">
import RichPreview from './RichPreview';
import { computed, ref, watch } from 'vue';
import type { CopyTarget, MarkdownConversion } from '../lib/ipc';
import { formatDiagnostic } from '../lib/diagnostics';

const props = defineProps<{
  label: string;
  result?: MarkdownConversion;
  failed: boolean;
}>();

const showText = ref(false);
watch(
  () => props.result?.target,
  () => {
    showText.value = false;
  },
);
const rich = computed(() => {
  const payload = props.result?.representations;
  const html = payload?.['text/html'] ?? payload?.['text/signal'];
  return html && html.length <= 128_000 ? html : undefined;
});
const text = computed(() => {
  const plain = props.result?.representations['text/plain'] ?? '';
  if (props.result?.target === 'discord' || props.result?.target === 'telegram')
    return plain.replace(/\|\|[\s\S]*?(?:\|\||$)/g, '[spoiler]');
  if (props.result?.target === 'reddit') return plain.replace(/>![\s\S]*?(?:!<|$)/g, '[spoiler]');
  return plain;
});
const markupTargets = new Set<CopyTarget>([
  'discord',
  'telegram',
  'reddit',
  'slack-api',
  'html-source',
  'whatsapp',
  'twitter',
]);
const warnings = computed(() =>
  props.result?.diagnostics
    .filter(
      (diagnostic) =>
        diagnostic.severity === 'warning' ||
        ['spoiler-omitted', 'formatting-omitted'].includes(diagnostic.code),
    )
    .map((diagnostic) => formatDiagnostic(diagnostic.message, diagnostic.code)),
);
const characterCount = computed(() => {
  const metrics = props.result?.metrics;
  if (!metrics) return '';
  return metrics.limit != null
    ? `${metrics.outputLength} / ${metrics.limit}`
    : `${metrics.outputLength} chars`;
});
const overLimit = computed(() => {
  const metrics = props.result?.metrics;
  return metrics?.limit != null && metrics.outputLength > metrics.limit;
});
</script>

<template>
  <div class="preview-output">
    <div class="preview-meta">
      <span class="preview-label">{{ label }}</span>
      <template v-if="result">
        <span class="metric" :class="{ 'over-limit': overLimit }">
          {{ characterCount }}
        </span>
        <span
          v-for="(warning, index) in warnings"
          :key="index"
          class="preview-note"
          :title="warning.tooltip"
        >
          <svg viewBox="0 0 16 16" width="11" height="11" fill="none" aria-hidden="true">
            <circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-width="1.4" />
            <path
              d="M8 7.2v3.6M8 5.2h.01"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
            />
          </svg>
          <span class="preview-note-text">{{ warning.label }}</span>
        </span>
        <button v-if="rich" class="preview-switch" type="button" @click="showText = !showText">
          {{ showText ? 'Formatted' : 'Text' }}
        </button>
      </template>
    </div>
    <RichPreview
      v-if="rich && !showText"
      :html="rich"
      tabindex="0"
      :aria-label="label + ' formatted preview'"
    />
    <pre
      v-else-if="result"
      class="preview-text"
      :class="{ 'preview-markup': markupTargets.has(result.target) }"
      tabindex="0"
      :aria-label="`${label} preview`"
      >{{ text }}</pre>
    <p v-else class="preview-placeholder" role="status">
      {{ failed ? 'Preview unavailable.' : 'Preparing preview…' }}
    </p>
  </div>
</template>
