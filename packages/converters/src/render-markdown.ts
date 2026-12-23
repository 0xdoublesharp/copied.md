import type { Blockquote, Heading, Parent, Root, Text } from 'mdast';
import remarkGfm from 'remark-gfm';
import remarkStringify, { type Options } from 'remark-stringify';
import { unified } from 'unified';
import { SKIP, visit } from 'unist-util-visit';
import { footnoteNumbers, htmlText } from './document';
import { renderText } from './render-text';

const options: Options = {
  bullet: '-',
  emphasis: '*',
  fences: true,
  listItemIndent: 'one',
};
const serializers = {
  reddit: unified()
    .use(remarkGfm)
    // Old Reddit does not support backslash breaks.
    .use(remarkStringify, {
      ...options,
      handlers: {
        break: (_node, _parent, state) => (state.stack.includes('tableCell') ? ' ' : '  \n'),
      },
    }),
  discord: unified()
    .use(remarkGfm)
    .use(remarkStringify, {
      ...options,
      handlers: {
        // Discord keeps every newline and shows the backslash.
        break: () => '\n',
        // It has no rules and reads the asterisks of two rules as bold markers.
        thematicBreak: () => '———',
        // It ends a quote at a marker without a space.
        blockquote(node: Blockquote, _parent, state, info) {
          const exit = state.enter('blockquote');
          const tracker = state.createTracker(info);
          tracker.move('> ');
          tracker.shift(2);
          const value = state.indentLines(
            state.containerFlow(node, tracker.current()),
            (line) => '> ' + line,
          );
          exit();
          return value;
        },
      },
    }),
};

/** Headings occupy one line in both destinations. */
function joinLines(heading: Heading) {
  visit(heading, ['break', 'text', 'inlineCode'] as const, (node, index, parent) => {
    if (node.type === 'break') (parent as Parent).children[index!] = { type: 'text', value: ' ' };
    else node.value = node.value.replace(/\r\n?|\n/g, ' ');
  });
}

export function renderMarkdown(tree: Root, target: 'reddit' | 'discord'): string {
  const numbers = footnoteNumbers(tree);
  visit(
    tree,
    [
      'html',
      'footnoteReference',
      'footnoteDefinition',
      'heading',
      'code',
      'list',
      'listItem',
      'table',
      'link',
      'image',
    ] as const,
    (node, position, parent) => {
      const index = position!;
      const siblings = (parent as Parent).children;
      switch (node.type) {
        case 'list':
          node.spread = false;
          break;
        case 'listItem': {
          // Neither an empty bullet nor an ordered start other than 1
          // can interrupt a paragraph without a blank line.
          const [label, nested] = node.children;
          if (
            node.children.length === 2 &&
            label.type === 'paragraph' &&
            nested.type === 'list' &&
            nested.children[0].children.length > 0 &&
            (nested.start == null || nested.start === 1)
          )
            node.spread = false;
          break;
        }
        case 'html': {
          const value = htmlText(node.value);
          // A bare text node at the root makes remark join block siblings
          // inline, which can swallow the following list or code fence.
          if (
            parent!.type === 'root' ||
            parent!.type === 'listItem' ||
            parent!.type === 'blockquote'
          ) {
            if (!value.trimEnd()) {
              siblings.splice(index, 1);
              return [SKIP, index];
            }
            siblings[index] = {
              type: 'paragraph',
              children: [{ type: 'text', value: value.trimEnd() }],
            };
          } else {
            siblings[index] = { type: 'text', value };
          }
          return [SKIP, index + 1];
        }
        case 'footnoteReference':
          siblings[index] = { type: 'text', value: '[' + numbers.get(node.identifier) + ']' };
          return [SKIP, index + 1];
        case 'footnoteDefinition': {
          const number = numbers.get(node.identifier);
          if (number === undefined) {
            siblings.splice(index, 1);
            return [SKIP, index];
          }
          // Keep links, emphasis and code in the note as Markdown.
          const label: Text = { type: 'text', value: '[' + number + ']' };
          const [first] = node.children;
          if (first?.type === 'paragraph') {
            label.value += ' ';
            first.children.unshift(label);
          } else node.children.unshift({ type: 'paragraph', children: [label] });
          siblings.splice(index, 1, ...node.children);
          return [SKIP, index];
        }
        case 'heading':
          if (target === 'discord' && node.depth > 3) node.depth = 3;
          joinLines(node);
          break;
        case 'code':
          // Discord prints the whole info string unless it is a bare language.
          if (target === 'discord') {
            node.meta = null;
            if (node.lang && !/^[\w+.#-]+$/.test(node.lang)) node.lang = null;
          }
          break;
        case 'table':
          if (target === 'discord') {
            siblings[index] = {
              type: 'code',
              value: renderText({ type: 'root', children: [node] }),
            };
            return [SKIP, index + 1];
          }
          break;
        case 'link':
          if (target === 'discord') {
            visit(node, 'image', (image, childIndex, owner) => {
              (owner as Parent).children[childIndex!] = {
                type: 'text',
                value: image.alt || 'Image',
              };
            });
          }
          break;
        case 'image':
          if (target === 'discord') {
            siblings[index] = {
              type: 'link',
              url: node.url,
              children: [{ type: 'text', value: node.alt || 'Image' }],
            };
            return [SKIP, index + 1];
          }
      }
    },
  );
  const output = serializers[target].stringify(tree);
  if (target === 'reddit') return output.trimEnd();
  // Discord shows character references literally. Skip code and escapes, which
  // can contain the same text from the source.
  return output
    .replace(
      /(?<!`)(`+)(?!`)[^]*?(?<!`)\1(?!`)|\\[^]|&#x([0-9A-F]+);/g,
      (match, _fence, code?: string) =>
        code ? String.fromCodePoint(Number.parseInt(code, 16)).replace(/[\r\n]/, ' ') : match,
    )
    .trimEnd();
}
