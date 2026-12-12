import { describe, it, expect, beforeEach, vi } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useUiStore } from '@/stores/ui.store';
import { Platform } from '@0xdoublesharp/copied-md-converters';

describe('useUiStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('starts with empty state', () => {
    const store = useUiStore();
    expect(store.inputMarkdown).toBe('');
    expect(store.selectedPlatform).toBeNull();
    expect(store.copied).toBe(false);
  });

  it('selects a platform', () => {
    const store = useUiStore();
    store.selectPlatform(Platform.Slack);
    expect(store.selectedPlatform).toBe('slack-paste');
  });

  it('resets copied flag when changing platform', () => {
    const store = useUiStore();
    store.copied = true;
    store.selectPlatform(Platform.Discord);
    expect(store.copied).toBe(false);
  });

  it('returns null conversionResult when no input', () => {
    const store = useUiStore();
    store.selectPlatform(Platform.Slack);
    expect(store.conversionResult).toBeNull();
  });

  it('returns null conversionResult when no platform selected', () => {
    const store = useUiStore();
    store.inputMarkdown = '**hello**';
    expect(store.conversionResult).toBeNull();
  });

  it('computes conversion result when both input and platform are set', () => {
    const store = useUiStore();
    store.inputMarkdown = '**hello**';
    store.selectPlatform(Platform.Slack);
    expect(store.conversionResult).not.toBeNull();
    expect(store.previewText).toBe('hello');
  });

  it('computes HTML converter result', () => {
    const store = useUiStore();
    store.inputMarkdown = '**hello**';
    store.selectPlatform('html-source');
    expect(store.previewText).toContain('<strong>hello</strong>');
  });

  it('keeps target-specific changes out of other previews and invalidates changed sources', () => {
    const store = useUiStore();
    store.inputMarkdown = '##### Read [the notes](./notes)';
    store.sourceUrl = 'https://example.org/';
    store.selectPlatform('discord');
    expect(store.previewText).toBe('### Read [the notes](https://example.org/notes)');
    store.selectPlatform('reddit');
    expect(store.previewText).toBe('##### Read [the notes](https://example.org/notes)');
    store.sourceUrl = 'https://new.example/';
    expect(store.previewText).toContain('https://new.example/notes');
    store.inputMarkdown = '**Hi**';
    store.selectPlatform('facebook');
    expect(store.previewText).toBe('Hi');
    store.decorativeUnicode = true;
    expect(store.previewText).not.toBe('Hi');
  });

  it('does not truncate for Twitter', () => {
    const store = useUiStore();
    store.inputMarkdown = '**' + 'A'.repeat(300) + '**';
    store.selectPlatform(Platform.Twitter);
    expect(store.previewText).toHaveLength(300);
    expect(store.conversionResult?.diagnostics[0]?.code).toBe('length-exceeded');
  });

  it('detects HTML payload', () => {
    const store = useUiStore();
    store.inputMarkdown = '**hello**';
    store.selectPlatform(Platform.Slack);
    expect(store.hasHtml).toBe(true);
  });

  it('no HTML payload for SMS', () => {
    const store = useUiStore();
    store.inputMarkdown = '**hello**';
    store.selectPlatform(Platform.SMS);
    expect(store.hasHtml).toBe(false);
  });

  it('resets all state', () => {
    const store = useUiStore();
    store.inputMarkdown = 'test';
    store.selectPlatform(Platform.Slack);
    store.copied = true;
    store.reset();
    expect(store.inputMarkdown).toBe('');
    expect(store.selectedPlatform).toBeNull();
    expect(store.copied).toBe(false);
  });

  it('marks as copied', () => {
    const store = useUiStore();
    store.markCopied();
    expect(store.copied).toBe(true);
  });

  it('clears copy feedback when a relative link resolves to a different page', () => {
    const store = useUiStore();
    store.inputMarkdown = '[Notes](notes)';
    store.selectPlatform(Platform.Telegram);
    store.sourceUrl = 'https://example.org/first/';
    expect(store.previewText).toContain('https://example.org/first/notes');
    store.markCopied();
    store.sourceUrl = 'https://example.org/second/';
    expect(store.previewText).toContain('https://example.org/second/notes');
    expect(store.copied).toBe(false);
  });

  it('clears expired copy feedback and rejects unknown formats', () => {
    vi.useFakeTimers();
    try {
      const store = useUiStore();
      store.markCopied();
      vi.advanceTimersByTime(1999);
      expect(store.copied).toBe(true);
      store.markCopied();
      vi.advanceTimersByTime(1999);
      expect(store.copied).toBe(true);
      vi.advanceTimersByTime(1);
      expect(store.copied).toBe(false);
      store.selectPlatform('obsolete');
      expect(store.selectedPlatform).toBeNull();
      expect(store.previewText).toBe('');
      expect(store.hasHtml).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });
});
