/* global Node, Element */
import { defineComponent, h, type VNodeChild } from 'vue';

const allowed = new Set([
  'b',
  'strong',
  'em',
  'i',
  'u',
  's',
  'del',
  'strike',
  'br',
  'hr',
  'pre',
  'code',
  'kbd',
  'blockquote',
  'p',
  'div',
  'ol',
  'li',
  'ul',
  'table',
  'thead',
  'tbody',
  'tr',
  'th',
  'td',
  'sup',
  'sub',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
]);

// Parse in inert template contents. Never adopt a source node, URL, style or
// event attribute into the webview. Only build the visible formatting again.
function children(node: Node, depth = 0): VNodeChild[] {
  if (depth > 80) return ['…'];
  return Array.from(node.childNodes, (child): VNodeChild => {
    if (child.nodeType === Node.TEXT_NODE) return child.textContent;
    if (child.nodeType !== Node.ELEMENT_NODE) return null;
    const element = child as Element;
    const name = element.localName;
    if (name === 'tg-spoiler' || element.getAttribute('data-spoiler')?.toLowerCase() === 'true')
      return h('span', { class: 'preview-spoiler' }, '[spoiler]');
    if (['script', 'style', 'iframe', 'object', 'svg', 'math', 'template'].includes(name))
      return null;
    const content = children(child, depth + 1);
    if (name === 'a') return h('span', { class: 'preview-link' }, content);
    if (name === 'span' && element.getAttribute('data-monospace') === 'true')
      return h('code', content);
    if (!allowed.has(name)) return content;
    const start = element.getAttribute('start');
    return h(
      name,
      name === 'ol' && start && /^\d{1,10}$/.test(start) ? { start: Number(start) } : {},
      content,
    );
  });
}

export default defineComponent({
  props: { html: { type: String, required: true } },
  setup(props) {
    return () => {
      const template = document.createElement('template');
      template.innerHTML = props.html;
      return h('div', { class: 'preview-text preview-rich' }, children(template.content));
    };
  },
});
