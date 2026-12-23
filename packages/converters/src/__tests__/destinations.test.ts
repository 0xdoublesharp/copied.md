import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { fromHtml } from 'hast-util-from-html';
import { visit } from 'unist-util-visit';
import { describe, expect, it } from 'vitest';
import { convertMarkdown, prepareMarkdown, targets } from '../conversion';

const fixture = readFileSync(
  fileURLToPath(new URL('./fixtures/clipboard-fidelity.md', import.meta.url)),
  'utf8',
);

describe('destination profiles', () => {
  // Mirrored in crates/copied-core/tests/destinations.rs.
  it.each([
    ['a  \nb', 'a\nb', 'a  \nb'],
    ['a<br>\nb<BR /> c', 'a\nb\nc', 'a  \nb  \nc'],
    ['a<br>\n**b**<br>`c`<i>d</i>', 'a\n**b**\n`c`d', 'a  \n**b**  \n`c`d'],
    ['a\n\n---\n\nb', 'a\n\n———\n\nb', 'a\n\n***\n\nb'],
    ['> a\n>\n> b', '> a\n> \n> b', '> a\n>\n> b'],
    ['### a<br>b', '### a b', '### a b'],
    ['a\n`b`\n===', '# a `b`', '# a `b`'],
    [
      'a[^1]\n\n[^1]: **b** <https://x.test>',
      'a\\[1]\n\n\\[1] **b** <https://x.test>',
      'a\\[1]\n\n\\[1] **b** <https://x.test>',
    ],
    ['a[^1]\n\n[^1]: - b', 'a\\[1]\n\n\\[1]\n\n- b', 'a\\[1]\n\n\\[1]\n\n- b'],
    ['a&#x20;', 'a', 'a&#x20;'],
    ['`&#x20;` \\&#x20; b', '`&#x20;` \\&#x20; b', '`&#x20;` \\&#x20; b'],
  ])('uses syntax that Discord and Reddit render for %j', (source, discord, reddit) => {
    expect(convertMarkdown(source, 'discord').representations['text/plain']).toBe(discord);
    expect(convertMarkdown(source, 'reddit').representations['text/plain']).toBe(reddit);
  });

  it.each([
    ['ts title="a.ts"', 'ts'],
    ['c++', 'c++'],
    ['{r}', ''],
    ['', ''],
  ])('keeps only a bare Discord code language from %j', (info, language) => {
    expect(
      convertMarkdown('```' + info + '\n&#x20;\n```', 'discord').representations['text/plain'],
    ).toBe('```' + language + '\n&#x20;\n```');
  });

  it('closes chat emphasis on each line', () => {
    const source = '**a\nb** *c<br>d* ~~e\nf~~ [g\nh](https://x.test)';
    expect(convertMarkdown(source, 'slack-api').representations['text/plain']).toBe(
      '*a*\n*b* _c_\n_d_ ~e~\n~f~ <https://x.test|g h>',
    );
    expect(convertMarkdown(source, 'whatsapp').representations['text/plain']).toBe(
      '*a*\n*b* _c_\n_d_ ~e~\n~f~ g\nh (https://x.test)',
    );
  });

  it('does not repeat an address after its own text', () => {
    const source = 'me@x.test www.x.test <https://x.test/?a=1&b=2> [x](https://x.test)';
    const expected = 'me@x.test www.x.test https://x.test/?a=1&b=2 x (https://x.test)';
    for (const target of ['plain-text', 'sms', 'telegram', 'whatsapp', 'signal'] as const)
      expect(convertMarkdown(source, target).representations['text/plain']).toBe(expected);
    expect(convertMarkdown(source, 'signal').representations['text/signal']).toBe(
      expected.replace('&', '&amp;'),
    );
    expect(
      convertMarkdown('**<https://x.test>**', 'twitter', { decorativeUnicode: true })
        .representations['text/plain'],
    ).toBe('https://x.test');
    expect(
      convertMarkdown(
        '[localhost:3000](http://localhost:3000) [x.test](http://x.test)',
        'plain-text',
      ).representations['text/plain'],
    ).toBe('localhost:3000 (http://localhost:3000) x.test (http://x.test)');
  });

  it('keeps table cells on one line without visible escapes', () => {
    const source = '| a | b |\n|-|-|\n| x\\|y | `p\\|q`<br>z |';
    for (const target of ['plain-text', 'sms', 'signal', 'telegram'] as const)
      expect(convertMarkdown(source, target).representations['text/plain']).toBe(
        'a | b\nx|y | p|q z',
      );
    expect(convertMarkdown('| a |\n|-|\n| x<br>y |', 'reddit').representations['text/plain']).toBe(
      '| a   |\n| --- |\n| x y |',
    );
  });

  it('separates pasted task markers from formatted or unspaced labels', () => {
    const source =
      '<p><input type="checkbox" checked><strong>Done</strong></p>\n' +
      '<p><input type="checkbox">Open</p>\n<p><input type="checkbox"></p>';
    expect(convertMarkdown(source, 'rich-text').representations['text/html']).toBe(
      '<p>☑ <strong>Done</strong></p>\n<p>☐ Open</p>\n<p>☐</p>',
    );
  });

  it('renders every format without mutating the shared document, options or diagnostics', () => {
    const source =
      fixture + '\n\n##### Detail\n\n[bad](custom:bad) [page](./path) ![alt](./icon) 🧑🏽‍💻';
    const options = { sourceUrl: 'https://example.org/', decorativeUnicode: true };
    const prepared = prepareMarkdown(source, options);
    const original = { ...options };
    options.sourceUrl = 'https://changed.example/';
    for (const { id } of [...targets, ...[...targets].reverse()]) {
      const result = prepared.convert(id);
      expect(result).toEqual(convertMarkdown(source, id, original));
      result.diagnostics[0].message = 'changed';
    }
  });

  it('counts mixed Unicode and unpaired surrogates without dropping text', () => {
    const text = '😀\ud800x\udc00😃';
    expect(convertMarkdown(text, 'plain-text').metrics.outputLength).toBe(5);
  });

  it.each(['discord', 'reddit'] as const)('preserves list structure on reparse in %s', (target) => {
    for (const input of [
      '- A\n\n  -\n  - B',
      '- A\n\n  0. B',
      '- A\n\n  1. B',
      '- A\n\n  - B\n\n  tail\n\n- C',
      '- A\n\n* B',
      '1. A\n\n1) B',
      '9. A\n\n   - x\n\n10. B\n\n    - y',
      '- [x] **Prune**\n\n  - Roses\n\nDone.',
    ]) {
      const output = convertMarkdown(input, target).representations['text/plain'];
      expect(convertMarkdown(output, 'rich-text').representations['text/html'], input).toEqual(
        convertMarkdown(input, 'rich-text').representations['text/html'],
      );
    }
    const blocks = 'Intro\n\n<div>Hello</div>\n\n<script>ignore</script>\n\n- A\n- B';
    expect(convertMarkdown(blocks, target).representations['text/plain']).toBe(
      'Intro\n\nHello\n\n- A\n- B',
    );
  });

  it('preserves nested Signal indentation even with a spoiler fallback', () => {
    const input = '- Parent\n\n  - One\n  - <span data-spoiler="true">private</span>';
    const result = convertMarkdown(input, 'signal').representations;
    expect(result['text/signal']).toContain('Parent<br>&nbsp;&nbsp;• One<br>&nbsp;&nbsp;• ');
    expect(result['text/plain']).toBe('• Parent\n  • One\n  • [spoiler omitted]');
  });

  it.each(targets)('checks list layout, task state and numbering in $id', ({ id }) => {
    const tight =
      '- Water\n- [x] Prune\n  - Roses\n  - Herbs\n- [ ] Plant\n\n## Plan\n\n9. Dig\n10. Sow';
    const loose =
      '- Water\n\n- [x] Prune\n\n  - Roses\n\n  - Herbs\n\n- [ ] Plant\n\n## Plan\n\n9. Dig\n\n10. Sow';
    const result = convertMarkdown(loose, id).representations;
    if (id === 'html-source') {
      expect(result['text/plain']).toContain('<p>Water</p>');
      expect(result['text/plain']).toContain('<input type="checkbox"');
      return;
    }
    expect(result).toEqual(convertMarkdown(tight, id).representations);
    expect(result['text/plain']).toContain('\n\n9. Dig\n10. Sow');
    const html = result['text/html'];
    if (html && id !== 'telegram') {
      expect(html).toContain('<li>Water</li>');
      expect(html).toContain('☑ Prune\n<ul>');
      expect(html).toContain('☐ Plant</li>');
      expect(html).toContain('<ol start="9">');
      expect(html).toContain('<h2>Plan</h2>');
    }
  });

  it('keeps item paragraphs and required blanks before nested numbering', () => {
    const source = '- One\n\n  Two\n\n- Three\n\n  9. Four\n\n  10. Five';
    for (const target of ['discord', 'reddit'] as const) {
      const output = convertMarkdown(source, target).representations['text/plain'];
      expect(output).toContain('One\n\n  Two');
      expect(output).toContain('Three\n\n  9. Four\n  10. Five');
      expect(convertMarkdown(output, 'html-source').representations['text/plain']).toContain(
        '<ol start="9">',
      );
    }
    expect(convertMarkdown(source, 'word').representations['text/html']).toContain(
      '<p>One</p>\n<p>Two</p>',
    );
  });

  it.each([
    ['teams', 'Teams', 'monospace'],
    ['word', 'Word', 'Consolas'],
  ] as const)('prepares %s tables and indented code for rich paste', (target, label, font) => {
    expect(targets).toContainEqual({ id: target, label, rich: true, enabledByDefault: false });
    const rich = convertMarkdown(fixture, target).representations;
    const generic = convertMarkdown(fixture, 'rich-text').representations;
    expect(rich['text/plain']).toBe(generic['text/plain']);
    expect(rich['text/html']).not.toBe(generic['text/html']);
    expect(rich['text/html']).toContain('border-collapse: collapse');
    expect(rich['text/html']).toContain(`font-family: ${font}`);
    expect(rich['text/html']).toContain('    publish("staging")');
    expect(rich['text/html']).toContain('href="https://example.org/rollout"');
    const structure: string[] = [];
    visit(fromHtml(rich['text/html']!, { fragment: true }), 'element', ({ tagName }) => {
      if (['ol', 'ul', 'table', 'th', 'td'].includes(tagName)) structure.push(tagName);
    });
    expect(structure).toEqual(['ol', 'ul', 'ul', 'table', 'th', 'th', 'td', 'td', 'td', 'td']);
  });

  it('generates WhatsApp message markup with visible destination URLs', () => {
    expect(targets).toContainEqual({
      id: 'whatsapp',
      label: 'WhatsApp',
      rich: false,
      enabledByDefault: false,
    });
    const { representations } = convertMarkdown(fixture, 'whatsapp');
    const plain = representations['text/plain'];
    expect(Object.keys(representations)).toEqual(['text/plain']);
    expect(plain).toContain('*Release readiness*');
    expect(plain).toContain('*Ready* for review, with _one_ follow-up and ~no migration~.');
    expect(plain).toContain('1. Review the rollout plan (https://example.org/rollout).');
    expect(plain).toContain('- Watch the queue.');
    expect(plain).toContain('> Keep the previous build until checks finish.');
    expect(plain).toContain('`check --dry-run`');
    expect(plain).toContain('```if ready:\n    publish("staging")```');
  });

  it('uses readable code rows for Slack composer tables and keeps other rich content', () => {
    const { representations } = convertMarkdown(fixture, 'slack-paste');
    expect(representations['text/html']).toContain('<strong>Ready</strong>');
    expect(representations['text/html']).toContain(
      '<pre><code>Service | Status\nWeb | Ready\nWorker | Logs (https://example.org/worker)</code></pre>',
    );
    expect(representations['text/html']).not.toContain('<table');
    expect(representations['text/plain']).toContain('Service | Status\nWeb | Ready');
    expect(convertMarkdown(fixture, 'rich-text').representations['text/html']).toContain('<table>');
  });

  it('keeps raw HTML Slack table cells distinct without copying unsafe links', () => {
    const markdown =
      '<table><tr><th>First</th><th>Second</th></tr>' +
      '<tr><td>A<br>B</td><td><a href="javascript:alert(1)">Label</a></td></tr></table>';
    const { representations } = convertMarkdown(markdown, 'slack-paste');
    expect(representations['text/plain']).toBe('First | Second\nA B | Label');
    expect(representations['text/html']).toBe(
      '<pre><code>First | Second\nA B | Label</code></pre>',
    );
  });

  it('keeps Slack table captions, bare URLs, and pipes inside a cell', () => {
    const markdown =
      '<table><caption>Details</caption><tbody><tr>' +
      '<td><a href="https://example.org/bare"></a></td>' +
      '<td><a href="https://example.org/named">https://example.org/named</a></td>' +
      '<td><a href="#internal">A|B</a></td>' +
      '</tr></tbody></table>';
    const { representations } = convertMarkdown(markdown, 'slack-paste');
    expect(representations['text/plain']).toBe(
      'Details\nhttps://example.org/bare | https://example.org/named | A\\|B',
    );
    expect(representations['text/html']).toContain(
      'https://example.org/bare | https://example.org/named | A\\|B',
    );
  });

  it('does not add mismatched WhatsApp code spans around backticks', () => {
    const markdown = 'Inline: ``a`b``\n\n~~~\nFence: ```\n~~~';
    expect(convertMarkdown(markdown, 'whatsapp').representations['text/plain']).toBe(
      'Inline: a`b\n\nFence: ```',
    );
  });
});
