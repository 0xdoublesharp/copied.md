# Changelog

## [2.1.0](https://github.com/0xdoublesharp/copied.md/releases/tag/v2.1.0) · 2026-12-11

### Desktop

- **Smart Paste** converts Markdown for the focused app and pastes it into a supported macOS text field. **Copy Selection As…** opens the picker directly from selected text. Both use macOS Accessibility.
- **Fix Last Paste…** reopens the original Markdown so you can choose another format without copying the source again.
- Preview rich formatting and the text fallback in the picker. Counts and warnings now cover the whole message.
- **Split message** lets you set a character budget, review each part and copy them in order. List numbers and code fences carry over. Copying something else stops the sequence.
- Save named formatting profiles, assign one to an app or use **Clean up** for a single copy.
- Optional history keeps up to ten recent conversions from the past hour in memory. Search or clear them in Settings.
- Fixed the first attempt to enable Launch at Login on macOS.

### Formatting and performance

- Removed extra blank lines between Telegram bullets and nested lists. Paragraphs, section breaks and whitespace inside code stay intact.
- Improved list spacing, task markers, nested numbering and table formatting across destinations. Fixed redundant heading emphasis and spoiler fallbacks in chat formats.
- Sped up conversions and rich-text-to-Markdown conversion. Switching formats reuses the parsed document and picker previews.

### Extensions and automation

- The browser extension can suggest a visible format for recognized web apps using the active tab’s hostname. Detection is off by default.
- The native CLI and MCP server now support formatting profiles and splitting messages into independently formatted parts.

The original keyboard shortcut is unchanged. Turn on **Settings → Paste tools → Enable extra shortcuts** to use **Control–Command–V** for Smart Paste on macOS.

## [2.0.1](https://github.com/0xdoublesharp/copied.md/releases/tag/v2.0.1) · 2026-11-30

- Restored the Twitter name and bird icon across the app.
- Fixed nested bold and italic text in the Twitter and Facebook converters.
- Reduced allocations in weighted character counting and skipped unnecessary work for text formats.
