# copied.md Desktop

Copy Markdown from another app, then press `⌃⌘C` on macOS or `Ctrl+Shift+Alt+C` on Windows or X11. Choose **Copy Markdown As…** from the tray menu to open the picker directly. On Wayland, check your [session capabilities](../../docs/app-store-and-packaging.md#session-capabilities) for clipboard and shortcut support.

## Choose how the shortcut works

- **Copy Last Used and Show Picker** copies immediately and opens the picker. Choose another format to replace the copy. This is the default.
- **Show Picker First** opens the picker and waits for you to choose.
- **Copy Last Used Only** copies immediately without opening the picker.

When the focused app has a visible format pinned, the shortcut uses that format. Otherwise, it tries to detect the app and use a visible matching format before falling back to your last-used format. Manage pins, auto-detection, and format visibility in **Settings…**. If the clipboard still holds the previous conversion, the next copy uses the original Markdown.

The picker shows the output, character count, and any available platform limits. Hover over a format to preview it, press `1`–`9` to choose a numbered format, or type to filter. Press `⌘K` on macOS or `Ctrl+K` on Windows or Linux to focus the filter. On macOS, the picker opens on the display under the pointer.

To convert copied HTML to GitHub Flavored Markdown, choose **Copy Rich Text as Markdown** from the tray menu.

## Paste tools

Select **Settings → Paste tools → Enable extra shortcuts** to turn on the shortcuts below. You can also use these actions from the tray with the shortcuts off.

| Action                     | macOS | Windows and X11  |
| -------------------------- | ----- | ---------------- |
| Smart Paste                | ⌃⌘V   | —                |
| Copy Selection As…         | ⌃⌘S   | —                |
| Fix Last Paste…            | ⌃⌘R   | Ctrl+Shift+Alt+R |
| Copy Rich Text as Markdown | ⌃⌘M   | Ctrl+Shift+Alt+M |
| Copy Next Part             | ⌃⌘N   | Ctrl+Shift+Alt+N |

**Smart Paste** converts the clipboard for the focused app and invokes its Paste command. **Copy Selection As…** opens the picker with the selected text and leaves your clipboard alone until you choose a format. Both use macOS Accessibility. Allow copied.md under System Settings → Privacy & Security → Accessibility to use them. If an app does not expose a standard editable field and Paste command, paste the conversion manually.

**Fix Last Paste…** reopens your last copied.md source even after another copy. Choose a new format, select the old text in the destination and paste to replace it. Recent copies are optional. When enabled, Settings lets you search and reopen up to ten local conversions from the past hour. Clear history to forget them and the last source. The app keeps these in memory and only records its own conversions.

### Preview and split a message

For rich formats, switch between the formatted preview and **Text** to see the fallback. Links are inactive. Text formats show the destination syntax. The count uses the full conversion.

Choose **Split message**, select a destination and set the character budget. Review the parts with **Previous** and **Next**. Copy a part and paste it, then use **Copy Next Part** until you reach the end. Copying something else stops the sequence. The splitter counts rendered text including Markdown delimiters and uses weighted counts for Twitter. It keeps list numbers and reopens code fences. If an item, link or code line is too long, increase the budget or shorten it. Messages containing raw HTML, footnotes or spoiler syntax can require manual splitting.

### Reusable styles

Use **Clean up** for an individual conversion. It unwraps a complete outer Markdown code fence, removes redundant heading emphasis and recognizes plain bullet lines that start with a bullet followed by whitespace. Code stays intact inside the document.

In **Settings → Formatting profiles**, save a named combination of cleanup, heading, link, table, spacing and bullet choices. Choose it in the picker or assign it to the active app. Spacing and dash markers affect text and chat output. Editors that accept native lists and paragraphs control their own spacing.

## Build from source

Install the platform dependencies for Tauri, the Rust toolchain pinned in [rust-toolchain.toml](../../rust-toolchain.toml), and the Node and pnpm versions specified in [package.json](../../package.json). [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

Run from `apps/desktop`. The UI and `src-tauri` each have their own lockfile.

```sh
pnpm --dir ui --ignore-workspace install --frozen-lockfile
pnpm --dir ui tauri dev
```

Build on the target operating system with `pnpm --dir ui tauri build`. For a universal macOS bundle, install the Apple silicon and Intel Rust targets before building.

```sh
pnpm --dir ui tauri build --target universal-apple-darwin --bundles app
```

Run the built desktop executable with `--self-test` to check isolated clipboard operations, stale-write detection, the copy engine, and the configuration round trip. On macOS, the test also binds and releases temporary F18 and F19 shortcuts.

See the [packaging guide](../../docs/app-store-and-packaging.md) for signing, installers, and how to bundle the [VS Code pasteboard helper](../vscode/README.md).
