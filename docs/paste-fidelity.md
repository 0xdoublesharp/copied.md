# Verify paste in a destination app

Use the same sample and composer for each copy. Record the client, its version, and the operating system. [Markdown sample](../packages/converters/src/__tests__/fixtures/clipboard-fidelity.md)

1. Open an empty draft in the receiving client. For Teams, open a self-chat and expand the message composer. Use the ordinary Paste command for both copies.
2. Copy the sample as **Rich Text**, paste it, and check the heading, nested list levels, visible `☑`/`☐` task checkboxes, table cells, link text and destination, and indented code.
3. Clear the draft. Enable **Teams** or **Word** in the format settings, copy the same sample with that profile, and paste into the same composer in both light and dark modes. Verify contrast for code and quotes and column alignment, then clear the draft without sending.
4. Compare the results. Release a dedicated profile when it preserves more structure while keeping what already works in Rich Text.

- For each paste format, compare a list with blank lines between bullets to the same list without them. Simple bullets should stay together, including nested tasks. Check that separate paragraphs, code, and the next section keep their spacing. **HTML Source** should preserve the original paragraph and checkbox elements.
- **Slack:** check that table rows remain aligned in monospace and surrounding text carries emphasis, links, and `☑`/`☐` task markers. For **Slack API (mrkdwn)**, verify pipe characters inside code-block tables do not render literal backslashes.
- In **Telegram**, check that bullets, numbered items, and tasks appear on consecutive lines. A nested list should start directly below its parent, even if the Markdown includes a blank line there. Separate paragraphs and sections should keep their blank lines.
  - When copying from the desktop app or native CLI, check that **Telegram for macOS** (`ru.keepcoder.Telegram`) parses the plain-text Telegram Markdown (`**bold**`, `__italic__`, `~~strike~~`, `` `code` ``, ` ```code``` `, `||spoiler||`) on send, including bold around inline code without stray backticks. Check that **Telegram Desktop** and **Telegram Web** preserve HTML styles and `<tg-spoiler>`.
  - When copying from an extension or the Node CLI, check that Telegram, Discord, and Reddit copies replace hidden text with `[spoiler omitted]` in every clipboard format.
- **Signal:** check that a rich paste conceals `<span data-spoiler="true">` and preserves bold, italic, strikethrough, and monospace, and that plain-text paste replaces the spoiler text with `[spoiler omitted]`.
- **Reddit:** check that four-space-indented code blocks and `>!spoilers!<` render cleanly in both Old Reddit and New Reddit.
- **Twitter:** check that the weighted character counter tracks CJK, emoji, and URLs against the 280-character limit and surfaces the warning without truncating clipboard text.
- **Reverse HTML → Markdown:** copy formatted content from VS Code, Google Docs, and a web page containing a table, choose **Copy Rich Text as Markdown**, and verify code indentation, inherited style resets, and GFM table structure survive intact.
