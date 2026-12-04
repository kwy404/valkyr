// Build time syntax highlighter. Hand rolled, small and predictable: one
// tokenizer driven by a per language table. Output is escaped HTML with
// <span class="tk-*"> wrappers (c comment, s string, n number, k keyword,
// t type, f function, a attribute or key, m macro or directive, o operator).

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

const words = (s) => new Set(s.split(/\s+/).filter(Boolean));

const C_LIKE_TYPES = 'void char short int long float double signed unsigned bool size_t uint8_t uint16_t uint32_t uint64_t int8_t int16_t int32_t int64_t';

const LANGS = {
  rust: {
    line: ['//'], block: [['/*', '*/']], str: ['"'], char: true, raw: true,
    kw: words('as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while'),
    types: words('u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize f32 f64 bool char str String Vec Option Result Some None Ok Err Box'),
    macro: /^[a-z_][a-z0-9_]*!/, attr: /^#!?\[[^\]]*\]/,
  },
  c: {
    line: ['//'], block: [['/*', '*/']], str: ['"', "'"], pre: true,
    kw: words('if else for while do return break continue switch case default struct typedef enum union static const extern sizeof goto NULL true false'),
    types: words(C_LIKE_TYPES),
  },
  cpp: {
    line: ['//'], block: [['/*', '*/']], str: ['"', "'"], pre: true,
    kw: words('if else for while do return break continue switch case default struct class typedef enum union static const constexpr extern sizeof namespace using template typename public private protected virtual override auto nullptr true false new delete this noexcept'),
    types: words(C_LIKE_TYPES + ' std string optional vector'),
  },
  csharp: {
    line: ['//'], block: [['/*', '*/']], str: ['"', "'"], verbatim: true,
    kw: words('using namespace class struct interface public private protected internal static readonly const void var new return if else for foreach in while do break continue switch case default try catch finally throw null true false this base override virtual abstract sealed async await out ref params get set using'),
    types: words('int long ulong uint short byte bool double float string object decimal char Task List Dictionary byte'),
    attr: /^\[[A-Z][A-Za-z]*(\([^)]*\))?\]/,
  },
  gdscript: {
    line: ['#'], block: [], str: ['"', "'"],
    kw: words('func var const if elif else for while in return extends class_name signal match pass break continue and or not true false null self await static enum'),
    types: words('int float bool String Vector3 Vector2 Array Dictionary Node HTTPRequest'),
    attr: /^@[a-z_]+/,
  },
  lua: {
    line: ['--'], block: [['--[[', ']]']], str: ['"', "'"],
    kw: words('local function end if then else elseif for in do while repeat until return break and or not nil true false'),
    types: words(''),
  },
  js: {
    line: ['//'], block: [['/*', '*/']], str: ['"', "'", '`'],
    kw: words('const let var function return if else for of in while do break continue switch case default new class extends import from export async await try catch finally throw typeof instanceof null undefined true false this'),
    types: words('Buffer JSON Math Date Promise Error Uint8Array'),
  },
  python: {
    line: ['#'], block: [], str: ['"', "'"], triple: true,
    kw: words('def return if elif else for in while import from as with try except finally raise class pass break continue and or not is None True False lambda yield async await'),
    types: words('int str bytes float bool dict list'),
    attr: /^@[A-Za-z_.]+/,
  },
  go: {
    line: ['//'], block: [['/*', '*/']], str: ['"', '`'],
    kw: words('package import func return if else for range var const type struct interface map chan go defer switch case default break continue nil true false'),
    types: words('string int int64 uint64 byte bool error float64'),
  },
  toml: { toml: true },
  json: { json: true },
  bash: { bash: true },
  http: { bash: true },
  text: { plain: true },
};

const ALIASES = { rs: 'rust', 'c++': 'cpp', hpp: 'cpp', h: 'c', cs: 'csharp', 'c#': 'csharp', gd: 'gdscript', javascript: 'js', mjs: 'js', node: 'js', ts: 'js', py: 'python', golang: 'go', sh: 'bash', shell: 'bash', console: 'bash', curl: 'bash', powershell: 'bash', ini: 'toml', jsonc: 'json', '': 'text', plain: 'text', txt: 'text' };

export function langOf(name) {
  const n = (name || '').toLowerCase();
  return LANGS[n] ? n : ALIASES[n] || 'text';
}

const span = (cls, text) => `<span class="tk-${cls}">${esc(text)}</span>`;

function hlJson(src) {
  return src.replace(/("(?:[^"\\]|\\.)*")(\s*:)?|(-?\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b)|\b(true|false|null)\b|([^"\d\-tfn]+|.)/g, (m, str, colon, num, lit, other) => {
    if (str) return colon ? span('a', str) + esc(colon) : span('s', str);
    if (num) return span('n', num);
    if (lit) return span('k', lit);
    return esc(m);
  });
}

function hlToml(src) {
  return src
    .split('\n')
    .map((line) => {
      const m = line.match(/^(\s*)(#.*)$/);
      if (m) return esc(m[1]) + span('c', m[2]);
      const sec = line.match(/^(\s*)(\[\[?[^\]]+\]\]?)(\s*(#.*)?)$/);
      if (sec) return esc(sec[1]) + span('t', sec[2]) + (sec[4] ? esc(sec[3].slice(0, sec[3].indexOf('#'))) + span('c', sec[4]) : esc(sec[3]));
      const kv = line.match(/^(\s*)([A-Za-z0-9_.\-"]+)(\s*=\s*)(.*)$/);
      if (kv) {
        let val = kv[4];
        let comment = '';
        const ci = val.search(/\s#(?=(?:[^"]*"[^"]*")*[^"]*$)/);
        if (ci >= 0) {
          comment = val.slice(ci);
          val = val.slice(0, ci);
        }
        const v = val.replace(/("(?:[^"\\]|\\.)*")|(\b-?\d[\d_.]*\b)|\b(true|false)\b|([^"\d]+|.)/g, (mm, s, n, b) => (s ? span('s', s) : n ? span('n', n) : b ? span('k', b) : esc(mm)));
        return esc(kv[1]) + span('a', kv[2]) + esc(kv[3]) + v + (comment ? esc(comment.match(/^\s*/)[0]) + span('c', comment.trim()) : '');
      }
      return esc(line);
    })
    .join('\n');
}

function hlBash(src) {
  return src
    .split('\n')
    .map((line) => {
      const cm = line.match(/^(\s*)(#.*)$/);
      if (cm) return esc(cm[1]) + span('c', cm[2]);
      let first = true;
      return line.replace(/("(?:[^"\\]|\\.)*"|'[^']*')|(\s--?[A-Za-z][\w-]*)|(\$[A-Za-z_]+|\$\{[^}]+\})|(\s#.*$)|([^\s"'$]+)|(\s+|.)/g, (m, str, flag, v, com, word) => {
        if (str) { first = false; return span('s', str); }
        if (flag) return esc(flag[0]) + span('a', flag.slice(1));
        if (v) return span('m', v);
        if (com) return esc(com[0]) + span('c', com.slice(1));
        if (word) {
          if (first && !/^[|&;>]/.test(word)) { first = false; return span('f', word); }
          if (/^(\||&&|;|>|\\)$/.test(word)) { first = word !== '\\'; return span('o', word); }
          return esc(word);
        }
        return esc(m);
      });
    })
    .join('\n');
}

function hlGeneric(src, L) {
  let out = '';
  let i = 0;
  const n = src.length;
  const isId = (ch) => /[A-Za-z0-9_]/.test(ch);
  while (i < n) {
    const rest = src.slice(i, i + 4);
    // Block comments first (Lua's --[[ starts like a line comment).
    let matched = false;
    for (const [open, close] of L.block) {
      if (src.startsWith(open, i)) {
        const end = src.indexOf(close, i + open.length);
        const j = end < 0 ? n : end + close.length;
        out += span('c', src.slice(i, j));
        i = j;
        matched = true;
        break;
      }
    }
    if (matched) continue;
    if (L.line.some((p) => src.startsWith(p, i))) {
      const end = src.indexOf('\n', i);
      const j = end < 0 ? n : end;
      out += span('c', src.slice(i, j));
      i = j;
      continue;
    }
    if (L.pre && src[i] === '#' && (i === 0 || src[i - 1] === '\n' || /^\s*$/.test(src.slice(src.lastIndexOf('\n', i - 1) + 1, i)))) {
      const end = src.indexOf('\n', i);
      const j = end < 0 ? n : end;
      const line = src.slice(i, j);
      const m = line.match(/^(#\s*\w+)(.*)$/);
      out += span('m', m ? m[1] : line) + (m ? esc(m[2]).replace(/(&lt;[^&]*&gt;|"[^"]*")/g, '<span class="tk-s">$1</span>') : '');
      i = j;
      continue;
    }
    if (L.attr) {
      const m = src.slice(i, i + 200).match(L.attr);
      if (m && (i === 0 || /[\s(]/.test(src[i - 1]))) {
        out += span('m', m[0]);
        i += m[0].length;
        continue;
      }
    }
    if (L.triple && (rest.startsWith('"""') || rest.startsWith("'''"))) {
      const q = rest.slice(0, 3);
      const end = src.indexOf(q, i + 3);
      const j = end < 0 ? n : end + 3;
      out += span('s', src.slice(i, j));
      i = j;
      continue;
    }
    if (L.raw && /^r#*"/.test(src.slice(i, i + 4)) && (i === 0 || !isId(src[i - 1]))) {
      const hashes = src.slice(i + 1).match(/^#*/)[0];
      const close = '"' + hashes;
      const end = src.indexOf(close, i + 2 + hashes.length);
      const j = end < 0 ? n : end + close.length;
      out += span('s', src.slice(i, j));
      i = j;
      continue;
    }
    const ch = src[i];
    const strStart = L.str.includes(ch) || (L.verbatim && ch === '@' && src[i + 1] === '"') || (L.raw && ch === 'b' && src[i + 1] === '"' && !isId(src[i - 1] || ' '));
    if (strStart && !(L.char && ch === "'")) {
      let j = i + 1;
      const q = ch === '@' || ch === 'b' ? '"' : ch;
      if (ch === '@' || ch === 'b') j++;
      while (j < n && src[j] !== q) {
        if (src[j] === '\\' && ch !== '@') j++;
        if (src[j] === '\n' && q !== '`') break;
        j++;
      }
      out += span('s', src.slice(i, j + 1));
      i = j + 1;
      continue;
    }
    if (L.char && ch === "'") {
      const m = src.slice(i, i + 12).match(/^'(\\.|[^\\'])'/);
      if (m) {
        out += span('s', m[0]);
        i += m[0].length;
        continue;
      }
      // Lifetime.
      const lt = src.slice(i, i + 40).match(/^'[a-z_]+/);
      if (lt) {
        out += span('m', lt[0]);
        i += lt[0].length;
        continue;
      }
    }
    if (/[0-9]/.test(ch) && (i === 0 || !isId(src[i - 1]))) {
      const m = src.slice(i, i + 40).match(/^(0x[0-9a-fA-F_]+|\d[\d_]*(\.\d[\d_]*)?([eE][+-]?\d+)?)([a-z]\w*)?/);
      out += span('n', m[0]);
      i += m[0].length;
      continue;
    }
    if (/[A-Za-z_]/.test(ch)) {
      const m = src.slice(i).match(/^[A-Za-z_][A-Za-z0-9_]*/);
      const w = m[0];
      if (L.macro && src[i + w.length] === '!' && src[i + w.length + 1] !== '=') {
        out += span('m', w + '!');
        i += w.length + 1;
        continue;
      }
      const after = src.slice(i + w.length).match(/^\s*\(/);
      if (L.kw.has(w)) out += span('k', w);
      else if (L.types.has(w)) out += span('t', w);
      else if (after) out += span('f', w);
      else if (/^[A-Z][a-z0-9]/.test(w) && w.length > 1) out += span('t', w);
      else if (/^[A-Z][A-Z0-9_]+$/.test(w) && w.length > 2) out += span('n', w);
      else out += esc(w);
      i += w.length;
      continue;
    }
    out += esc(ch);
    i++;
  }
  return out;
}

/** Highlights `src` as `lang`. Returns escaped HTML. */
export function highlight(src, lang) {
  const L = LANGS[langOf(lang)];
  if (L.plain) return esc(src);
  if (L.json) return hlJson(src);
  if (L.toml) return hlToml(src);
  if (L.bash) return hlBash(src);
  return hlGeneric(src, L);
}

export const LANG_LABEL = { rust: 'Rust', c: 'C', cpp: 'C++', csharp: 'C#', gdscript: 'GDScript', lua: 'Lua', js: 'JavaScript', python: 'Python', go: 'Go', toml: 'TOML', json: 'JSON', bash: 'Shell', http: 'HTTP', text: 'Text' };
