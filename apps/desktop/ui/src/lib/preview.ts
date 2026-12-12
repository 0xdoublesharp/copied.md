import { shallowRef, watch } from 'vue';
import type { CopyTarget, DesktopApi, MarkdownConversion } from './ipc';

export function useMarkdownPreview(
  api: DesktopApi,
  source: () => string | undefined,
  target: () => CopyTarget | undefined,
  operation?: () => number,
) {
  const result = shallowRef<MarkdownConversion>();
  const failed = shallowRef(false);
  // Keep at most one successful preview per format for the current copy.
  const previews = new Map<CopyTarget, MarkdownConversion>();
  let generation = 0;

  watch(
    [source, target, () => operation?.()],
    ([markdown, target, opId], [previousSource, , previousOpId], onCleanup) => {
      const request = ++generation;
      if (markdown !== previousSource || opId !== previousOpId) previews.clear();
      result.value = target && previews.get(target);
      failed.value = false;
      if (markdown == null || !target || result.value) return;

      const timer = window.setTimeout(async () => {
        try {
          const conversion = await api.preview(markdown, target, null, false);
          if (request === generation) {
            previews.set(target, conversion);
            result.value = conversion;
          }
        } catch {
          if (request === generation) failed.value = true;
        }
      }, 50);
      onCleanup(() => {
        ++generation;
        window.clearTimeout(timer);
      });
    },
    { immediate: true },
  );

  return { result, failed };
}
