import { describe, expect, it } from 'vitest';
import { convertMarkdown, getConverter, Platform } from '../index';

const copy = (platform: Platform, markdown: string) => getConverter(platform).convert(markdown);

describe('Markdown fidelity', () => {
  it('resolves reference links and retains footnotes in text', () => {
    const result = copy(
      Platform.SMS,
      'Read [the report][r].[^n]\n\n[r]: https://example.com\n[^n]: A note.',
    );
    expect(result.payload['text/plain']).toContain('the report (https://example.com)');
    expect(result.payload['text/plain']).toContain('A note.');
  });

  it('writes matching HTML footnote links and anchors', () => {
    const result = copy(Platform.HTML, 'Footnote.[^n]\n\n[^n]: Notes.');
    const html = result.payload['text/html'] ?? '';
    const fragments = [...html.matchAll(/href="#([^"]+)"/g)];
    expect(fragments).toHaveLength(2);
    for (const fragment of fragments) expect(html).toContain(`id="${fragment[1]}"`);
  });

  it('preserves ordered list starts and nesting in Reddit', () => {
    expect(copy(Platform.Reddit, '3. Parent\n   - Child\n4. Next').payload['text/plain']).toBe(
      '3. Parent\n   - Child\n4. Next',
    );
  });

  it('leaves ordinary Telegram prose intact', () => {
    const prose = 'Plan - Review costs 2. Next we ship.';
    expect(copy(Platform.Telegram, prose).payload['text/plain']).toBe(prose);
  });

  it('keeps Telegram bullets together in RTF and plain text with labeled links', () => {
    const report = [
      '# Project update',
      '',
      '- **Shipped.** See [the rollout][r].',
      '- **Next.** Check `main` and the *draft*.',
      '',
      '[r]: https://example.com/releases/1',
    ].join('\n');
    const { representations } = convertMarkdown(report, 'telegram');
    expect(representations['text/rtf']).toMatch(/\{\\rtf1/);
    expect(representations['text/rtf']).toContain('\\pard\\sb0\\sa0');
    expect(representations['text/rtf']).toContain('{\\b Shipped.}');
    expect(representations['text/rtf']).toContain('HYPERLINK "https://example.com/releases/1"');
    expect(representations['text/rtf']).toContain('{\\fldrslt the rollout}');
    expect(representations['text/rtf']).toContain('.\\par\n\\u8226? {\\b Next.}');
    expect(representations['text/plain']).toBe(
      'Project update\n\n• Shipped. See the rollout (https://example.com/releases/1).\n• Next. Check main and the draft.',
    );
  });

  it('keeps Telegram RTF literal text and URL fields separate', () => {
    const { representations } = convertMarkdown(
      '**Café ☕** `{x} \\b` [local](javascript:bad) [safe](<https://example.com/café?q="x">)',
      'telegram',
    );
    const rtf = representations['text/rtf'];
    expect(rtf).toContain('Caf\\u233? \\u9749?');
    expect(rtf).toContain('\\{x\\} \\\\b');
    expect(rtf).toContain('HYPERLINK "https://example.com/caf%C3%A9?q=%22x%22"');
    expect(rtf).not.toContain('javascript:');
  });

  it.each(['telegram', 'discord', 'reddit'] as const)(
    'omits spoiler contents without losing surrounding formatting for %s',
    (target) => {
      const markdown =
        '- **First**\n- <SPAN DATA-SPOILER="TRUE">[private](https://example.org/private)</span>\n- Last';
      const { representations, diagnostics } = convertMarkdown(markdown, target);
      for (const value of Object.values(representations)) {
        expect(value).not.toContain('private');
        expect(value).toContain('spoiler omitted');
        expect(value).toContain('Last');
      }
      expect(diagnostics).toContainEqual(
        expect.objectContaining({ code: 'spoiler-omitted', severity: 'info' }),
      );
      if (target === 'telegram') {
        expect(representations['text/html']).toBe(
          '• <strong>First</strong><br>• [spoiler omitted]<br>• Last',
        );
        expect(representations['text/rtf']).toContain('{\\b First}');
      } else {
        expect(representations['text/plain']).toContain('**First**');
      }
    },
  );

  it.each([
    ['<div>Before <span data-spoiler="true">private</span> after</div>', 'info'],
    ['Before <span data-spoiler="true"><span>private</span> hidden</span> after', 'info'],
    ['Before <span data-spoiler="true">private', 'warning'],
    ['Before **<span data-spoiler="true">private** hidden</span>', 'warning'],
  ])('protects complex Telegram spoilers in every representation (%s)', (markdown, severity) => {
    const { representations, diagnostics } = convertMarkdown(markdown, 'telegram');
    expect(diagnostics).toContainEqual(
      expect.objectContaining({ code: 'spoiler-omitted', severity }),
    );
    for (const value of Object.values(representations)) {
      expect(value).toContain('Before');
      expect(value).toContain('[spoiler omitted]');
      expect(value).not.toMatch(/private|hidden/);
    }
  });

  it('keeps literal spoiler examples in code', () => {
    const literal = '<span data-spoiler="true">example</span>';
    const result = convertMarkdown('`' + literal + '`', 'telegram');
    expect(result.representations['text/plain']).toBe(literal);
    expect(result.diagnostics).toEqual([]);
  });

  it('leaves ordinary spans alongside hidden text visible', () => {
    const source = '<span class="note">Public</span> <span data-spoiler="true">private</span>';
    expect(convertMarkdown(source, 'telegram').representations['text/plain']).toBe(
      'Public [spoiler omitted]',
    );
  });

  it('emits one pair of markers for nested italic and strikethrough', () => {
    const source = '*outer _inner_ end* ~~old ~older~ end~~';
    expect(convertMarkdown(source, 'telegram').representations['text/html']).toBe(
      '<em>outer inner end</em> <s>old older end</s>',
    );
    expect(convertMarkdown(source, 'whatsapp').representations['text/plain']).toBe(
      '_outer inner end_ ~old older end~',
    );
  });

  it('does not repeat emphasis already supplied by a heading', () => {
    const source = '## **Portfolio** update';
    expect(convertMarkdown(source, 'telegram').representations['text/html']).toBe(
      '<strong>Portfolio update</strong>',
    );
    for (const target of ['slack-api', 'whatsapp'] as const) {
      expect(convertMarkdown(source, target).representations['text/plain']).toBe(
        '*Portfolio update*',
      );
    }
  });

  it('keeps pipes literal in Slack API code tables', () => {
    const source = '| Test | Link |\n| --- | --- |\n| A\\|B | [Docs](https://example.org) |';
    expect(convertMarkdown(source, 'slack-api').representations['text/plain']).toBe(
      '```\nTest | Link\nA|B | <https://example.org|Docs>\n```',
    );
  });

  it('emits visible Telegram HTML bullets, spacing, and bold headings', () => {
    const markdown = [
      '# Project update',
      '',
      '3. **Shipped.** See [the rollout](https://example.com).',
      '   - Check `main`.',
      '4. **Next.** Review the *draft*.',
    ].join('\n');
    const html = convertMarkdown(markdown, 'telegram').representations['text/html'];
    expect(html).toBe(
      '<strong>Project update</strong><br><br>3. <strong>Shipped.</strong> See <a href="https://example.com">the rollout</a>.' +
        '<br>&nbsp;&nbsp;&nbsp;• Check <code>main</code>.<br>4. <strong>Next.</strong> Review the <em>draft</em>.',
    );
  });

  it('preserves paragraphs within Telegram tasks and spacing between sections', () => {
    const markdown = '## Portfolio\n\n- [x] First\n\n  Detail\n\n- [ ] Next\n\n## Notes\n\nEnd';
    const { representations } = convertMarkdown(markdown, 'telegram');
    expect(representations['text/plain']).toBe(
      'Portfolio\n\n• [x] First\n\n  Detail\n• [ ] Next\n\nNotes\n\nEnd',
    );
    expect(representations['text/html']).toBe(
      '<strong>Portfolio</strong><br><br>• [x] First<br><br>&nbsp;&nbsp;Detail<br>• [ ] Next<br><br><strong>Notes</strong><br><br>End',
    );
  });

  it('keeps nested Telegram bullets together even in loose lists', () => {
    const tight = '- Water\n- [x] Prune\n  - Roses\n  - Herbs\n\n## Plan';
    const loose = '- Water\n\n- [x] Prune\n\n  - Roses\n\n  - Herbs\n\n## Plan';
    const expected = convertMarkdown(tight, 'telegram').representations;
    expect(expected['text/plain']).toBe('• Water\n• [x] Prune\n  • Roses\n  • Herbs\n\nPlan');
    expect(convertMarkdown(loose, 'telegram').representations).toEqual(expected);
    const mixed = '- First\n\n  Details\n\n  - Child\n\n  More details\n- Next';
    expect(convertMarkdown(mixed, 'telegram').representations['text/plain']).toBe(
      '• First\n\n  Details\n  • Child\n\n  More details\n• Next',
    );
    expect(convertMarkdown(mixed, 'plain-text').representations['text/plain']).toBe(
      '• First\n\n  Details\n\n  • Child\n\n  More details\n• Next',
    );
  });

  it('keeps code block indentation without allowing HTML injection in Telegram HTML', () => {
    const markdown = '```\n  <script>\n\t0\n```\n\n[the draft](<https://example.com/?q="x"&y=z>)';
    const representations = convertMarkdown(markdown, 'telegram').representations;
    expect(representations['text/html']).toContain('<pre>  &lt;script&gt;&#10;\t0</pre>');
    expect(representations['text/html']).toContain(
      'href="https://example.com/?q=&quot;x&quot;&amp;y=z"',
    );
    expect(representations['text/rtf']).not.toContain('\\tab 0');
  });

  it('keeps quotes and code intact next to Telegram HTML lists and paragraphs', () => {
    const markdown = [
      'Intro',
      '',
      '- Item',
      '  > First',
      '  >',
      '  > Second',
      '',
      '  ```',
      '    code',
      '  ```',
      '',
      'After',
    ].join('\n');
    expect(convertMarkdown(markdown, 'telegram').representations['text/html']).toBe(
      'Intro<br><br>• Item<br><blockquote>First<br><br>Second</blockquote><br><pre>  code</pre><br>After',
    );
  });

  it('pairs rich HTML with readable text and handles unsafe or remote content', () => {
    const markdown =
      '**Bold** [local](custom:ignored) ![Illustration](https://example.com/image.png)';
    for (const target of ['rich-text', 'slack-paste', 'telegram'] as const) {
      const result = convertMarkdown(markdown, target);
      expect(result.representations['text/plain']).toContain('Bold local Illustration');
      expect(result.representations['text/html']).toContain('<strong>Bold</strong>');
      expect(result.representations['text/html']).not.toMatch(/<img|custom:/);
      expect(result.diagnostics.map(({ code }) => code)).toContain('unsupported-url');
    }
  });

  it('keeps Slack API markup separate from clipboard paste', () => {
    const markdown = 'Read [the report](https://example.com).';
    expect(convertMarkdown(markdown, 'slack-paste').representations['text/plain']).toBe(
      'Read the report (https://example.com).',
    );
    expect(convertMarkdown(markdown, 'slack-api').representations['text/plain']).toBe(
      'Read <https://example.com|the report>.',
    );
  });

  it('counts Twitter text by platform weights without removing content', () => {
    const plain = '漢'.repeat(140) + ' https://example.com';
    const result = convertMarkdown(plain, 'twitter');
    expect(result.representations['text/plain']).toBe(plain);
    expect(result.metrics).toMatchObject({ outputLength: 304, limit: 280 });
    expect(result.diagnostics.map(({ code }) => code)).toContain('length-exceeded');
  });
});
