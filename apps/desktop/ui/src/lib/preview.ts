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
    ([markdown, target, opId], [previousSource, previousTarget, previousOpId], onCleanup) => {
      const request = ++generation;
      const newSource = markdown !== previousSource || opId !== previousOpId;
      if (newSource) previews.clear();
      result.value = target && previews.get(target);
      failed.value = false;
      if (markdown == null || !target || result.value) return;

      const update = async () => {
        try {
          const conversion = await api.preview(markdown, target, null, false);
          if (request === generation) {
            previews.set(target, conversion);
            result.value = conversion;
          }
        } catch {
          if (request === generation) failed.value = true;
        }
      };
      // Show the first preview immediately. Coalesce rapid pointer and key
      // changes within one frame before issuing another IPC request.
      let timer: number | undefined;
      if (newSource || !previousTarget || !operation) void update();
      else timer = window.setTimeout(update, 16);
      onCleanup(() => {
        ++generation;
        window.clearTimeout(timer);
      });
    },
    { immediate: true },
  );

  return { result, failed };
}
