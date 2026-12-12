import type { Parent, Root } from 'mdast';
import remarkGfm from 'remark-gfm';
import remarkStringify from 'remark-stringify';
import { unified } from 'unified';
import { SKIP, visit } from 'unist-util-visit';
import { footnoteNumbers, htmlText } from './document';
import { renderText } from './render-text';

const serializer = unified().use(remarkGfm).use(remarkStringify, {
  bullet: '-',
  emphasis: '*',
  fences: true,
  listItemIndent: 'one',
});

export function renderMarkdown(tree: Root, target: 'reddit' | 'discord'): string {
  const numbers = footnoteNumbers(tree);
  visit(
    tree,
    [
      'html',
      'footnoteReference',
      'footnoteDefinition',
      'heading',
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
          const note = renderText({ type: 'root', children: node.children });
          siblings[index] = {
            type: 'paragraph',
            children: [{ type: 'text', value: '[' + number + '] ' + note }],
          };
          return [SKIP, index + 1];
        }
        case 'heading':
          if (target === 'discord' && node.depth > 3) node.depth = 3;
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
  return serializer.stringify(tree).trimEnd();
}
