import { applyInlineStyle, setWindowsInnerHTML } from './common';
import { parseHtml, type HtmlElement, type HtmlNode } from './html';
import { textNode_ } from './symbols';
import * as web from './web';
import { Br } from './br';
import { Button } from './button';
import { Img } from './img';
import { Input } from './input';
import { Scroll } from './scroll';
import { Text } from './text';
import { TextArea } from './textarea';

const CLASSES: Record<string, new () => any> = {
  div: web.Div,
  section: web.Section,
  header: web.Header,
  footer: web.Footer,
  article: web.Article,
  main: web.Main,
  nav: web.Nav,
  aside: web.Aside,
  figure: web.Figure,
  figcaption: web.Figcaption,
  address: web.Address,
  details: web.Details,
  summary: web.Summary,
  hgroup: web.Hgroup,
  dl: web.Dl,
  dt: web.Dt,
  dd: web.Dd,
  form: web.Form,
  fieldset: web.Fieldset,
  legend: web.Legend,
  picture: web.Picture,
  hr: web.Hr,
  table: web.Table,
  caption: web.Caption,
  thead: web.Thead,
  tbody: web.Tbody,
  tfoot: web.Tfoot,
  tr: web.Tr,
  td: web.Td,
  th: web.Th,
  col: web.Col,
  colgroup: web.Colgroup,
  ul: web.Ul,
  ol: web.Ol,
  li: web.Li,
  p: web.P,
  span: web.Span,
  code: web.Code,
  pre: web.Pre,
  blockquote: web.Blockquote,
  a: web.A,
  h1: web.H1,
  h2: web.H2,
  h3: web.H3,
  h4: web.H4,
  h5: web.H5,
  h6: web.H6,
  b: web.B,
  strong: web.Strong,
  em: web.Em,
  i: web.I,
  small: web.Small,
  mark: web.Mark,
  sub: web.Sub,
  sup: web.Sup,
  u: web.U,
  ins: web.Ins,
  s: web.S,
  strike: web.S,
  del: web.Del,
  abbr: web.Abbr,
  cite: web.Cite,
  dfn: web.Dfn,
  q: web.Q,
  kbd: web.Kbd,
  samp: web.Samp,
  var: web.Var,
  time: web.Time,
  label: web.Label,
  output: web.Output,
  bdi: web.Bdi,
  scroll: Scroll,
  button: Button,
  select: web.Select,
  option: web.Option,
  optgroup: web.OptGroup,
};

const PHRASING = new Set(['data', 'bdo', 'big', 'tt', 'ruby', 'rt', 'rp', 'wbr', 'font']);

function textOf(nodes: HtmlNode[]): string {
  return nodes.map((n) => (typeof n === 'string' ? n : textOf(n.children))).join('');
}

function create(el: HtmlElement): any {
  const a = el.attrs;
  switch (el.tag) {
    case 'img': {
      const img = new Img();
      if (a.src) img.src = a.src;
      return img;
    }
    case 'input': {
      const input = new Input() as any;
      if (a.type) input.type = a.type;
      if ('value' in a) input.value = a.value;
      return input;
    }
    case 'textarea': {
      const area = new TextArea() as any;
      area.value = textOf(el.children).replace(/^\n/, '');
      return area;
    }
    case 'br':
      return new Br();
  }
  const Cls = CLASSES[el.tag] ?? (PHRASING.has(el.tag) ? web.Span : web.Div);
  return new Cls();
}

const CONTROL_ATTRIBUTES = ['name', 'placeholder', 'min', 'max', 'step', 'pattern', 'minlength', 'maxlength', 'accept', 'form', 'label', 'for', 'colspan', 'rowspan', 'span'];
// On whenever present, whatever their value.
const CONTROL_FLAGS = ['required', 'readonly', 'autofocus', 'checked', 'multiple', 'selected', 'formnovalidate', 'novalidate', 'disabled'];

function applyControlAttributes(view: any, el: HtmlElement) {
  const a = el.attrs;
  if (el.tag === 'button' || el.tag === 'option') {
    if ('value' in a) view.value = a.value;
    if (a.type) view.type = a.type;
  }
  for (const name of CONTROL_ATTRIBUTES) if (name in a && name in view) view[name] = a[name];
  for (const name of CONTROL_FLAGS) {
    if (!(name in a)) continue;
    if (name in view) view[name] = true;
    else if (name === 'disabled') view.isEnabled = false;
  }
}

function applyAttributes(view: any, el: HtmlElement) {
  const a = el.attrs;
  if (a.id) view.id = a.id;
  if (a.class) view.className = a.class;
  if (a.href && 'href' in view) view.href = a.href;
  if (a.width && /^\d+(\.\d+)?$/.test(a.width)) view.style.width = Number(a.width);
  if (a.height && /^\d+(\.\d+)?$/.test(a.height)) view.style.height = Number(a.height);
  if (a.style) applyInlineStyle(view, a.style);
  if (a.tabindex) view.tabIndex = a.tabindex;
  if (a.title) view.title = a.title;
  if ('alt' in a && el.tag === 'img') view.alt = a.alt;
  for (const name in a) if ((name === 'role' || name.startsWith('aria-')) && name in view) view[name] = a[name];
  applyControlAttributes(view, el);
  if ('open' in a && el.tag === 'details') view.open = true;
}

function append(parent: any, nodes: HtmlNode[]) {
  const inline = parent instanceof Text;
  for (const node of nodes) {
    if (typeof node === 'string') {
      if (!inline && !node.trim()) continue;
      parent.insertBefore({ nodeType: 3, nodeName: '#text', data: node }, null);
      continue;
    }
    if (node.tag === 'br' && inline) {
      parent.insertBefore({ nodeType: 3, nodeName: 'br', data: '' }, null);
      continue;
    }
    const child = create(node);
    applyAttributes(child, node);
    parent.addChild(child);
    if (node.tag !== 'img' && node.tag !== 'input' && node.tag !== 'textarea' && node.tag !== 'br') append(child, node.children);
  }
}

function clear(view: any) {
  const children = [...((view._children as any[]) ?? [])].reverse();
  for (const c of children) {
    if (!c) continue;
    if (c[textNode_]) view.removeChild({ [textNode_]: c[textNode_] });
    else view.removeChild(c);
  }
}

setWindowsInnerHTML((view, html) => {
  clear(view);
  append(view, parseHtml(html));
});
