/**
 * Rewrites the container query syntax core's CSS parsers don't take, `@container` and the `cq*`
 * units, into declarations they carry along. `container-queries.ts` reads those back.
 *
 *   @container card (width > 400px) { .title { padding: 2cqw } }
 *   .title { --mason-container: card (width > 400px); --mason-cq-padding: 2cqw }
 */
const CONTAINER = '--mason-container';
const CQ = '--mason-cq-';
const CQ_UNIT = /(?:^|[^\w-])[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?cq(?:w|h|i|b|min|max)(?![\w-])/i;

/** The index after a string, comment or escape at `i`, or `i` when there is none. */
function skip(css, i) {
  const ch = css[i];
  if (ch === '\\') return i + 2;
  if (ch === '/' && css[i + 1] === '*') {
    const end = css.indexOf('*/', i + 2);
    return end < 0 ? css.length : end + 2;
  }
  if (ch !== '"' && ch !== "'") return i;
  for (let j = i + 1; j < css.length; j++) {
    if (css[j] === '\\') j++;
    else if (css[j] === ch) return j + 1;
  }
  return css.length;
}

/** The statements of a block: `{ head, body }` for one with a block of its own, else `{ text }`. */
function statements(css) {
  const out = [];
  let start = 0;
  let round = 0;
  for (let i = 0; i < css.length;) {
    const next = skip(css, i);
    if (next !== i) {
      i = next;
      continue;
    }
    const ch = css[i];
    if (ch === '(' || ch === '[') round++;
    else if (ch === ')' || ch === ']') round--;
    else if (ch === ';' && round <= 0) {
      out.push({ text: css.slice(start, i + 1) });
      start = i + 1;
    } else if (ch === '{') {
      let depth = 1;
      let end = i + 1;
      while (end < css.length && depth) {
        const after = skip(css, end);
        if (after !== end) {
          end = after;
          continue;
        }
        if (css[end] === '{') depth++;
        else if (css[end] === '}') depth--;
        end++;
      }
      out.push({ head: css.slice(start, i), body: css.slice(i + 1, depth ? end : end - 1) });
      start = i = end;
      round = 0;
      continue;
    }
    i++;
  }
  if (start < css.length) out.push({ text: css.slice(start) });
  return out;
}

const withoutComments = (text) => text.replace(/\/\*[^]*?\*\//g, ' ');
const nameOf = (head) => (/^\s*@([\w-]+)/.exec(withoutComments(head)) || [])[1]?.toLowerCase();

function hasCqUnit(text) {
  let out = '';
  for (let i = 0; i < text.length; ) {
    const next = skip(text, i);
    if (next !== i) {
      out += text[i] === '\\' ? '_' : ' ';
      i = next;
    } else {
      out += text[i++];
    }
  }
  return CQ_UNIT.test(out);
}

function declaration(text) {
  if (!CQ_UNIT.test(text) || !hasCqUnit(text)) return text;
  const match = /^((?:\s|\/\*[^]*?\*\/)*)([\w-]+)(\s*:)/.exec(text);
  return match ? `${match[1]}${CQ}${match[2]}${text.slice(match[1].length + match[2].length)}` : text;
}

const markers = (queries) => queries.map((query) => `${CONTAINER}: ${query}; `).join('');

/** A style rule, and after it what its nested `@container` blocks hold. */
function styleRule(head, body, queries) {
  let own = '';
  let nested = '';
  for (const { text, head: inner, body: block } of statements(body)) {
    if (text !== undefined) own += declaration(text);
    else if (nameOf(inner) === 'container') nested += styleRule(head.trim(), block, [...queries, queryOf(inner)]);
    else own += `${inner}{${flatten(block, [])}}`;
  }
  return `${head}{ ${markers(queries)}${own.trim()} }${nested && `\n${nested}`}`;
}

const queryOf = (head) =>
  withoutComments(head)
    .replace(/^\s*@container/i, '')
    .replace(/\s+/g, ' ')
    .trim();

function flatten(css, queries) {
  let out = '';
  for (const { text, head, body } of statements(css)) {
    if (text !== undefined) {
      out += text;
      continue;
    }
    const at = nameOf(head);
    if (at === 'container') out += flatten(body, [...queries, queryOf(head)]);
    else if (at === 'media' || at === 'supports' || at === 'layer' || at === 'document') out += `${head}{${flatten(body, queries)}}`;
    else if (at) out += `${head}{${body}}`;
    else out += styleRule(head, body, queries);
  }
  return out;
}

function flattenContainerRules(css) {
  return /@container|cq(?:w|h|i|b|min|max)/i.test(css) ? flatten(css, []) : css;
}

module.exports = { CONTAINER, CQ, flattenContainerRules };
