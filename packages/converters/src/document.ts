import { fromHtml } from 'hast-util-from-html';
import type { Element, Parent as HtmlParent } from 'hast';
import type { Definition, Heading, ListItem, Parent, Root, Text } from 'mdast';
import remarkGfm from 'remark-gfm';
import remarkParse from 'remark-parse';
import { unified } from 'unified';
import { SKIP, visit } from 'unist-util-visit';
import type { Diagnostic } from './types';

const parser = unified().use(remarkParse).use(remarkGfm);
const phrasingParents = new Set([
  'paragraph',
  'heading',
  'tableCell',
  'strong',
  'emphasis',
  'delete',
  'link',
  'linkReference',
]);
const allowedProtocols = new Set(['http:', 'https:', 'mailto:']);

export function safeUrl(value: string, sourceUrl?: string): string | undefined {
  if (value.startsWith('#')) return value;
  try {
    const url = new URL(value, sourceUrl);
    if (!allowedProtocols.has(url.protocol)) return undefined;
    return /^[a-z][a-z\d+.-]*:/i.test(value) ? value : url.href;
  } catch {
    return undefined;
  }
}

// Keep this intentionally narrow, like copied-core's simple_blocks. A single
// ambiguous line sends the whole document through the normal GFM parser.
export function simpleBlocks(markdown: string): Root | undefined {
  const tree: Root = { type: 'root', children: [] };
  let blank = true;
  let marker: string | undefined;
  for (const line of markdown.split(/\r?\n/)) {
    if (!line) {
      blank = true;
      continue;
    }
    const match = /^(?:(#{1,6}|[-+*]|\d{1,9}\.) )?(\p{L}[\p{L}\p{N} .,!?'()-]*)$/u.exec(line);
    if (!match || line.endsWith(' ') || /www\./i.test(line)) return;
    const [, prefix, value] = match;
    const children: Text[] = [{ type: 'text', value }];
    if (!prefix) {
      if (!blank) return;
      tree.children.push({ type: 'paragraph', children });
    } else if (prefix.startsWith('#')) {
      tree.children.push({ type: 'heading', depth: prefix.length as Heading['depth'], children });
    } else {
      const last = tree.children.at(-1);
      const bullet = prefix.slice(-1);
      const item: ListItem = {
        type: 'listItem',
        spread: false,
        checked: null,
        children: [{ type: 'paragraph', children }],
      };
      if (last?.type === 'list') {
        if (marker !== bullet) return;
        last.spread ||= blank;
        last.children.push(item);
      } else {
        const start = bullet === '.' ? Number.parseInt(prefix, 10) : null;
        if (!blank && start !== null && prefix !== '1.') return;
        marker = bullet;
        tree.children.push({
          type: 'list',
          ordered: start !== null,
          start,
          spread: false,
          children: [item],
        });
      }
    }
    blank = false;
  }
  return tree;
}

export function readMarkdown(markdown: string, sourceUrl?: string) {
  const simple = simpleBlocks(markdown);
  if (simple) return { tree: simple, diagnostics: [] };
  const tree = parser.parse(markdown);
  const definitions = new Map<string, Definition>();
  const diagnostics = new Map<Diagnostic['code'], Diagnostic>();

  if (markdown.includes(']:')) {
    visit(tree, 'definition', (node, index, parent) => {
      if (!definitions.has(node.identifier)) definitions.set(node.identifier, node);
      (parent as Parent).children.splice(index!, 1);
      return [SKIP, index!];
    });
  }

  // The source newline that usually follows an inline tag belongs to the same
  // break and would otherwise add a blank line.
  if (/<br/i.test(markdown)) {
    visit(tree, 'html', (node, index, parent) => {
      const siblings = (parent as Parent).children;
      if (!/^<br\s*\/?>$/i.test(node.value) || !phrasingParents.has(parent!.type)) return;
      siblings[index!] = { type: 'break' };
      const next = siblings[index! + 1];
      if (next?.type !== 'text') return;
      next.value = next.value.trimStart();
      if (!next.value) siblings.splice(index! + 1, 1);
    });
  }

  // Remark supplies a definition for reference nodes and a string alt for image nodes.
  visit(
    tree,
    ['link', 'image', 'linkReference', 'imageReference'] as const,
    (node, index, parent) => {
      const definition = 'identifier' in node ? definitions.get(node.identifier)! : node;
      const destination = definition.url;
      const url = destination && safeUrl(destination, sourceUrl);

      if (!url && destination) {
        const hasProtocol = /^[a-z][a-z\d+.-]*:/i.test(destination.trim());
        const code = hasProtocol ? 'unsupported-url' : 'relative-url';
        diagnostics.set(code, {
          code,
          severity: 'warning',
          message: hasProtocol
            ? 'An unsupported link destination was omitted.'
            : 'A relative link needs an original page URL.',
        });
      }
      if (url && 'url' in node) {
        node.url = url;
        return;
      }
      const replacement =
        'children' in node
          ? url
            ? [{ type: 'link' as const, url, title: definition.title, children: node.children }]
            : node.children
          : url
            ? [{ type: 'image' as const, url, title: definition.title, alt: node.alt }]
            : [{ type: 'text' as const, value: node.alt! }];
      (parent as Parent).children.splice(index!, 1, ...replacement);
      if (!url) return [SKIP, index!];
      return index! + 1;
    },
  );

  return { tree, diagnostics: [...diagnostics.values()] };
}

interface HtmlTextOptions {
  escapeText?: (value: string) => string;
  renderLink?: (element: Element, label: string) => string;
  renderSpan?: (element: Element, content: string) => string;
  renderTable?: (element: Element) => string;
}

export function htmlText(source: string, options?: HtmlTextOptions): string {
  return htmlNodeText(fromHtml(source, { fragment: true }), options);
}

export function htmlNodeText(
  root: HtmlParent,
  { escapeText = (value) => value, renderLink, renderSpan, renderTable }: HtmlTextOptions = {},
): string {
  const ignored = new Set(['script', 'style', 'template', 'iframe', 'object']);
  const blocks = new Set(['p', 'div', 'section', 'article', 'li', 'tr', 'br']);
  function text(parent: HtmlParent): string {
    return parent.children
      .map((node) => {
        if (node.type === 'text') return escapeText(node.value);
        if (node.type !== 'element' || ignored.has(node.tagName)) return '';
        if (node.tagName === 'table' && renderTable) return renderTable(node) + '\n';
        const value =
          node.tagName === 'img' ? escapeText(String(node.properties.alt ?? '')) : text(node);
        if (node.tagName === 'a' && renderLink) return renderLink(node, value);
        if (node.tagName === 'span' && renderSpan) return renderSpan(node, value);
        return blocks.has(node.tagName) ? `${value}\n` : value;
      })
      .join('');
  }
  return text(root);
}

export function footnoteNumbers(tree: Root): Map<string, number> {
  const numbers = new Map<string, number>();
  function collect(parent: Parent) {
    for (const node of parent.children) {
      if ('children' in node) collect(node);
      else if (node.type === 'footnoteReference' && !numbers.has(node.identifier))
        numbers.set(node.identifier, numbers.size + 1);
    }
  }
  collect(tree);
  return numbers;
}
