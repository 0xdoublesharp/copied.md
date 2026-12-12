import remarkGfm from 'remark-gfm';
import remarkParse from 'remark-parse';
import { unified } from 'unified';
import { describe, expect, it } from 'vitest';
import { simpleBlocks } from '../document';

const parser = unified().use(remarkParse).use(remarkGfm);

describe('simple block parsing', () => {
  it('agrees with GFM at adjacent block boundaries', () => {
    const lines = ['Note', '## Note', '- A', '* B', '+ C', '0. D', '1. E', '01. F', '10. G'];
    for (const left of lines)
      for (const right of lines)
        for (const separator of ['\n', '\n\n', '\n\n\n']) {
          const source = left + separator + right;
          const fast = simpleBlocks(source);
          if (fast) {
            const full = JSON.stringify(parser.parse(source), (key, value) =>
              key === 'position' ? undefined : value,
            );
            expect(fast, source).toEqual(JSON.parse(full));
          }
        }
  });

  it('matches GFM for supported messages, headings and flat lists', () => {
    for (const source of [
      '',
      '\n',
      'Hello, world!\r\n',
      'Café 東京\n\nAnother paragraph',
      '# Heading\n\n- First.\n\n- Second\n\n## Next\n\n9. Read\n10. Go',
      'Intro\n* One\n* Two',
      '+ A\n\n+ B\n\nDone',
      'Intro\n1. One\n2. Two',
      '0. First\n002. Next',
      '### Title\n- Ready\n- Set\n- Go\n',
    ]) {
      const full = JSON.stringify(parser.parse(source), (key, value) =>
        key === 'position' ? undefined : value,
      );
      expect(simpleBlocks(source), source).toEqual(JSON.parse(full));
    }
  });

  it('defers the whole document for ambiguous syntax or inline markup', () => {
    for (const source of [
      'Line\nbreak',
      'a  \nb',
      'www.example.org',
      'See WWW.Example.com',
      'a@b.com',
      'http://x.org',
      '# Header #',
      '####### Title',
      '\ufeffBOM',
      '- [x] done',
      '- A\n  - B',
      '* A\n- B',
      'Intro\n9. Not a list',
      'Intro\n01. Not a list',
      'a &amp; b',
      '1234567890. Too long',
      '# A\n\n<div>html</div>',
      '~~strike~~',
      '    pre',
      'Hello\0',
      'a\n---',
      'Trailing ',
    ])
      expect(simpleBlocks(source), source).toBeUndefined();
  });
});
