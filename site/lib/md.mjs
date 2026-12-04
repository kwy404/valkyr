// A small Markdown renderer for the docs content files. It covers what the
// content uses and nothing more: front matter, headings with anchors,
// paragraphs, lists, tables, fenced code, callouts (::: note), raw HTML
// lines, and two build directives on their own line:
//   @include <repo path> [lines=a-b] [lang=x] [title=...]
//   @gen <name> [args...]
// Links may use doc:<slug>[#hash] and home:[#hash]; the caller resolves them.

export const escHtml = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/**
 * Line breaks for inline code. `s` is escaped text. A token may only break
 * where a reader expects it: after '/', '.', '_' and ',', between the
 * parts of a '::' path and before the '?' and '&' of a query, marked with
 * <wbr>. Each part that holds a hyphen or other
 * punctuation the browser would break at is kept whole in a nowrap span, so
 * valkyr-core never ends up as "valkyr-" and "core" on two lines. Parts
 * longer than 30 characters are left alone so they can still wrap at their
 * own hyphens instead of overflowing a narrow screen.
 */
export function codeBreaks(s) {
  return String(s).replace(/[^\s]+/g, (tok) => {
    // Numbers such as 0.97 and v1.2 stay whole: a dot only breaks before a letter.
    // Query strings break before '?' and '&' and after a comma.
    const raw = tok.split(/(?<=[^/.:_]\/)(?=[\p{L}\p{N}_<&{*])|(?<=[\p{L}\p{N})\]]\.)(?=[\p{L}_])|(?<=[\p{L}\p{N}]_)(?=[\p{L}\p{N}])|(?<=[\p{L}\p{N}>)]::)(?=[\p{L}_<&*])|(?<=[\p{L}\p{N};])(?=\?|&amp;)|(?<=,)(?=[^\s,])/u);
    // Pieces under three characters (the "e." of e.g.) join the next one, and
    // a file extension stays with its name (openapi.json, seq.rs).
    const parts = [];
    for (const p of raw) {
      const last = parts[parts.length - 1];
      if (last && (last.length < 3 || (last.endsWith('.') && /^[a-z]{1,5}\/?[,;]?$/.test(p)))) parts[parts.length - 1] += p;
      else parts.push(p);
    }
    if (parts.length > 1 && parts[parts.length - 1].length < 3) parts[parts.length - 2] += parts.pop();
    return parts
      .map((p) => {
        const plain = p.replace(/&[a-z]+;/g, '<');
        return /[^\p{L}\p{N}_./:]/u.test(plain) && plain.length <= 30 ? `<span class="nw">${p}</span>` : p;
      })
      .join('<wbr>');
  });
}

export function slugify(s) {
  return String(s)
    .toLowerCase()
    .replace(/<[^>]+>/g, '')
    .replace(/`/g, '')
    .replace(/[^a-z0-9\u3040-\u30ff\u3400-\u9fff\s._-]/g, '')
    .trim()
    .replace(/[\s._]+/g, '-')
    .replace(/-+/g, '-')
    .replace(/^-|-$/g, '') || 'section';
}

export function parseFrontMatter(src) {
  const meta = {};
  let body = src.replace(/\r\n/g, '\n');
  const m = body.match(/^---\n([\s\S]*?)\n---\n/);
  if (m) {
    for (const line of m[1].split('\n')) {
      const kv = line.match(/^([A-Za-z_]+):\s*(.*)$/);
      if (kv) meta[kv[1]] = kv[2].trim();
    }
    body = body.slice(m[0].length);
  }
  return { meta, body };
}

/** Inline formatting. `link(href)` maps doc:/home: links. */
export function inline(text, link = (h) => h) {
  const codes = [];
  let s = text.replace(/`([^`]+)`/g, (_, c) => {
    codes.push(`<code>${codeBreaks(escHtml(c))}</code>`);
    return `\u0000${codes.length - 1}\u0000`;
  });
  // Raw inline HTML tags the content may use are kept; everything else is escaped.
  const tags = [];
  s = s.replace(/<\/?(kbd|br|abbr|span|strong|em|sup|sub)(\s[^>]*)?\/?>/g, (t) => {
    tags.push(t);
    return `\u0001${tags.length - 1}\u0001`;
  });
  s = escHtml(s).replace(/&quot;/g, '"');
  s = s
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, label, href) => {
      const h = link(href);
      const ext = /^https?:/.test(h);
      return `<a href="${escHtml(h)}"${ext ? ' rel="noopener"' : ''}>${label}</a>`;
    })
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/(^|[\s(])\*([^*\s][^*]*)\*/g, '$1<em>$2</em>');
  s = s.replace(/\u0001(\d+)\u0001/g, (_, i) => tags[+i]);
  return s.replace(/\u0000(\d+)\u0000/g, (_, i) => codes[+i]);
}

/**
 * Renders a Markdown body. Hooks:
 *   code(src, lang, meta)  -> html for a fenced block
 *   include(args)          -> html for @include
 *   gen(name, args)        -> html for @gen
 *   link(href)             -> url
 * Returns { html, toc: [{level, id, text}] }.
 */
export function render(body, hooks) {
  const link = hooks.link || ((h) => h);
  const lines = body.replace(/\r\n/g, '\n').split('\n');
  const out = [];
  const toc = [];
  const ids = new Set();
  let i = 0;
  const uniqueId = (text) => {
    let id = slugify(text);
    let k = 2;
    while (ids.has(id)) id = `${slugify(text)}-${k++}`;
    ids.add(id);
    return id;
  };
  const isBlockStart = (l) => /^(#{1,4}\s|```|:::|\||@include\s|@gen\s|<|\s*[-*]\s|\s*\d+\.\s|>\s?)/.test(l);
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
      continue;
    }
    let m;
    if ((m = line.match(/^(#{1,4})\s+(.*?)(\s+\{#([a-z0-9-]+)\})?\s*$/))) {
      const level = m[1].length;
      const text = m[2];
      const id = m[4] || uniqueId(text);
      if (m[4]) ids.add(id);
      const htmlText = inline(text, link);
      if (level >= 2 && level <= 3) toc.push({ level, id, text: htmlText.replace(/<[^>]+>/g, '') });
      out.push(`<h${level} id="${id}">${htmlText}${level > 1 ? `<a class="anchor" href="#${id}" aria-hidden="true" tabindex="-1">#</a>` : ''}</h${level}>`);
      i++;
      continue;
    }
    if ((m = line.match(/^```\s*([\w#+.-]*)\s*(.*)$/))) {
      const lang = m[1];
      const meta = m[2];
      const buf = [];
      i++;
      while (i < lines.length && !/^```\s*$/.test(lines[i])) buf.push(lines[i++]);
      i++;
      out.push(hooks.code(buf.join('\n'), lang, meta));
      continue;
    }
    if ((m = line.match(/^:::\s*(\w+)\s*(.*)$/))) {
      const kind = m[1];
      const title = m[2];
      const buf = [];
      i++;
      while (i < lines.length && !/^:::\s*$/.test(lines[i])) buf.push(lines[i++]);
      i++;
      if (kind === 'tabs') {
        out.push(hooks.tabs(buf.join('\n')));
        continue;
      }
      const inner = render(buf.join('\n'), { ...hooks, nested: true }).html;
      out.push(hooks.callout ? hooks.callout(kind, title ? inline(title, link) : '', inner) : `<div class="callout callout-${kind}">${inner}</div>`);
      continue;
    }
    if ((m = line.match(/^@include\s+(.*)$/))) {
      out.push(hooks.include(parseArgs(m[1])));
      i++;
      continue;
    }
    if ((m = line.match(/^@gen\s+(\S+)\s*(.*)$/))) {
      out.push(hooks.gen(m[1], parseArgs(m[2])));
      i++;
      continue;
    }
    if (line.startsWith('|')) {
      const rows = [];
      while (i < lines.length && lines[i].startsWith('|')) rows.push(lines[i++]);
      out.push(table(rows, link));
      continue;
    }
    if (/^\s*([-*]|\d+\.)\s/.test(line)) {
      const ordered = /^\s*\d+\./.test(line);
      const items = [];
      while (i < lines.length && lines[i].trim() && (/^\s*([-*]|\d+\.)\s/.test(lines[i]) || /^\s{2,}\S/.test(lines[i]))) {
        if (/^\s*([-*]|\d+\.)\s/.test(lines[i]) && !/^\s{2,}/.test(lines[i])) items.push(lines[i].replace(/^\s*([-*]|\d+\.)\s+/, ''));
        else if (/^\s{2,}([-*])\s/.test(lines[i])) items.push('\u0002' + lines[i].replace(/^\s*[-*]\s+/, ''));
        else items[items.length - 1] += ' ' + lines[i].trim();
        i++;
      }
      const tag = ordered ? 'ol' : 'ul';
      let html = `<${tag}>`;
      let sub = false;
      items.forEach((it, k) => {
        if (it.startsWith('\u0002')) {
          if (!sub) {
            html = html.replace(/<\/li>$/, '');
            html += '<ul>';
            sub = true;
          }
          html += `<li>${inline(it.slice(1), link)}</li>`;
          if (!items[k + 1] || !items[k + 1].startsWith('\u0002')) {
            html += '</ul></li>';
            sub = false;
          }
        } else html += `<li>${inline(it, link)}</li>`;
      });
      out.push(html + `</${tag}>`);
      continue;
    }
    if (line.startsWith('<')) {
      const buf = [];
      while (i < lines.length && lines[i].trim()) buf.push(lines[i++]);
      out.push(buf.join('\n'));
      continue;
    }
    if (line.startsWith('>')) {
      const buf = [];
      while (i < lines.length && lines[i].startsWith('>')) buf.push(lines[i++].replace(/^>\s?/, ''));
      out.push(`<blockquote>${render(buf.join('\n'), hooks).html}</blockquote>`);
      continue;
    }
    const buf = [line];
    i++;
    while (i < lines.length && lines[i].trim() && !isBlockStart(lines[i])) buf.push(lines[i++]);
    out.push(`<p>${inline(buf.join(' '), link)}</p>`);
  }
  return { html: out.join('\n'), toc };
}

function splitRow(r) {
  const cells = [];
  let cur = '';
  let code = false;
  const s = r.trim().replace(/^\|/, '').replace(/\|$/, '');
  for (let k = 0; k < s.length; k++) {
    const ch = s[k];
    if (ch === '`') code = !code;
    if (ch === '\\' && s[k + 1] === '|') {
      cur += '|';
      k++;
      continue;
    }
    if (ch === '|' && !code) {
      cells.push(cur.trim());
      cur = '';
    } else cur += ch;
  }
  cells.push(cur.trim());
  return cells;
}

function table(rows, link) {
  const head = splitRow(rows[0]);
  const align = rows[1] && /^\|?\s*:?-+/.test(rows[1]) ? splitRow(rows[1]).map((c) => (c.endsWith(':') ? 'right' : '')) : [];
  const body = rows.slice(align.length ? 2 : 1).map(splitRow);
  const td = (c, k, tag) => `<${tag}${align[k] ? ' class="num"' : ''}>${inline(c, link)}</${tag}>`;
  return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${escHtml(head.join(', ').replace(/`/g, ''))}"><table><thead><tr>${head.map((c, k) => td(c, k, 'th')).join('')}</tr></thead><tbody>${body
    .map((r) => `<tr>${r.map((c, k) => td(c, k, 'td')).join('')}</tr>`)
    .join('')}</tbody></table></div>`;
}

export function parseArgs(s) {
  const args = { _: [] };
  const re = /(\w+)=("([^"]*)"|\S+)|("([^"]*)"|\S+)/g;
  let m;
  while ((m = re.exec(s))) {
    if (m[1]) args[m[1]] = m[3] !== undefined ? m[3] : m[2];
    else args._.push(m[5] !== undefined ? m[5] : m[4]);
  }
  return args;
}
