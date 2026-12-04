// Reads configuration structs straight from the Rust sources so the docs
// list every option with its real default and doc comment. Only the shapes
// used in this repository are understood: `pub struct X { /// doc  pub f: T, }`
// and `impl Default for X { fn default() -> Self { X { f: expr, ... } } }`,
// plus `#[serde(default = "fn")]` with `fn fn() -> T { expr }`.

function balancedEnd(src, open) {
  // `open` is the index of an opening brace; returns the index after its match.
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    const ch = src[i];
    if (ch === '"') {
      i++;
      while (i < src.length && src[i] !== '"') {
        if (src[i] === '\\') i++;
        i++;
      }
      continue;
    }
    if (ch === '/' && src[i + 1] === '/') {
      i = src.indexOf('\n', i);
      if (i < 0) return src.length;
      continue;
    }
    if (ch === '{' || ch === '(' || ch === '[') depth++;
    else if (ch === '}' || ch === ')' || ch === ']') {
      depth--;
      if (depth === 0) return i + 1;
    }
  }
  return src.length;
}

/** Struct fields with docs, types and serde default functions. */
export function structFields(src, name) {
  const m = new RegExp(`pub struct ${name}\\s*\\{`).exec(src);
  if (!m) return null;
  const start = m.index + m[0].length - 1;
  const body = src.slice(start + 1, balancedEnd(src, start) - 1);
  const fields = [];
  let doc = [];
  let serdeDefault = null;
  let skip = false;
  for (const raw of body.split('\n')) {
    const line = raw.trim();
    if (line.startsWith('///')) {
      doc.push(line.replace(/^\/\/\/\s?/, ''));
      continue;
    }
    const sd = line.match(/#\[serde\(.*default\s*=\s*"([a-z_]+)"/);
    if (sd) serdeDefault = sd[1];
    else if (/#\[serde\(.*\bdefault\b/.test(line)) serdeDefault = '';
    if (/#\[serde\(.*skip/.test(line)) skip = true;
    const f = line.match(/^pub\s+([a-z_0-9]+)\s*:\s*(.+?),?$/);
    if (f) {
      if (!skip) fields.push({ name: f[1], type: f[2].replace(/,$/, ''), doc: doc.join(' ').replace(/\s+/g, ' ').trim(), serdeDefault });
      doc = [];
      serdeDefault = null;
      skip = false;
    }
  }
  return fields;
}

function splitTopLevel(body) {
  const parts = [];
  let depth = 0;
  let cur = '';
  for (let i = 0; i < body.length; i++) {
    const ch = body[i];
    if (ch === '/' && body[i + 1] === '/') {
      const e = body.indexOf('\n', i);
      i = e < 0 ? body.length : e;
      continue;
    }
    if (ch === '"') {
      let j = i + 1;
      while (j < body.length && body[j] !== '"') {
        if (body[j] === '\\') j++;
        j++;
      }
      cur += body.slice(i, j + 1);
      i = j;
      continue;
    }
    if ('{(['.includes(ch)) depth++;
    if ('})]'.includes(ch)) depth--;
    if (ch === ',' && depth === 0) {
      parts.push(cur);
      cur = '';
    } else cur += ch;
  }
  if (cur.trim()) parts.push(cur);
  return parts.map((p) => p.trim()).filter(Boolean);
}

/** Raw default expressions per field from `impl Default for name`. */
export function defaults(src, name) {
  const m = new RegExp(`impl Default for ${name}\\s*\\{[\\s\\S]*?fn default\\(\\)\\s*->\\s*Self\\s*\\{`).exec(src);
  if (!m) return null;
  const fnStart = m.index + m[0].length - 1;
  const fnBody = src.slice(fnStart + 1, balancedEnd(src, fnStart) - 1);
  const lit = new RegExp(`(?:${name}|Self)\\s*\\{`).exec(fnBody);
  if (!lit) return null;
  const s = lit.index + lit[0].length - 1;
  const inner = fnBody.slice(s + 1, balancedEnd(fnBody, s) - 1);
  const out = {};
  for (const part of splitTopLevel(inner)) {
    const kv = part.match(/^([a-z_0-9]+)\s*:\s*([\s\S]+)$/);
    if (kv) out[kv[1]] = kv[2].replace(/\s+/g, ' ').trim();
    else if (/^[a-z_0-9]+$/.test(part)) out[part] = part;
  }
  return out;
}

/** Body expression of `fn name() -> T { expr }`. */
export function fnValue(src, name) {
  const m = new RegExp(`fn ${name}\\(\\)\\s*->[^{]*\\{`).exec(src);
  if (!m) return null;
  const s = m.index + m[0].length - 1;
  return src.slice(s + 1, balancedEnd(src, s) - 1).replace(/\s+/g, ' ').trim();
}

/** Turns a Rust default expression into a short TOML-ish display value. */
export function displayValue(expr, type = '') {
  if (expr == null) return null;
  let e = expr.trim();
  if (/^Some\((.*)\)$/.test(e)) e = e.match(/^Some\((.*)\)$/)[1];
  if (e === 'None') return 'unset';
  if (/^[\d_.\s*+\-/()]+$/.test(e)) {
    const v = Function(`"use strict";return (${e.replace(/_/g, '')})`)();
    if (/f64|f32/.test(type) || /\./.test(e)) return Number.isInteger(v) ? v.toFixed(1) : String(+v.toPrecision(12));
    return String(v);
  }
  if (e === 'true' || e === 'false') return e;
  let sm;
  if ((sm = e.match(/^"([^"]*)"\.(?:into|to_string|to_owned)\(\)$/)) || (sm = e.match(/^String::from\("([^"]*)"\)$/))) return `"${sm[1]}"`;
  if (/^(Vec::new\(\)|vec!\[\]|BTreeMap::new\(\)|HashMap::new\(\)|BTreeSet::new\(\)|Default::default\(\)|String::new\(\))$/.test(e)) return /String/.test(type) ? '""' : /Map/.test(type) ? '{}' : /Vec|Set/.test(type) ? '[]' : 'default';
  if ((sm = e.match(/^vec!\[(.*)\]$/))) {
    const items = splitTopLevel(sm[1]).map((x) => {
      const q = x.match(/^"([^"]*)"\.(?:into|to_string)\(\)$/);
      return q ? `"${q[1]}"` : x;
    });
    if (items.every((x) => x.length < 30)) return `[${items.join(', ')}]`;
    return 'see below';
  }
  if ((sm = e.match(/^[A-Z][A-Za-z]*::([A-Z][A-Za-z]*)$/))) return `"${sm[1].replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase()}"`;
  if (/::default\(\)$/.test(e)) return 'section';
  if (/^[a-z_]+\(\)$/.test(e)) return 'see below';
  return e.length > 40 ? 'see below' : e;
}

function typeDefault(type) {
  if (/^bool$/.test(type)) return 'false';
  if (/^Option</.test(type)) return 'unset';
  if (/^(Vec|BTreeSet|HashSet)</.test(type)) return '[]';
  if (/Map</.test(type)) return '{}';
  if (/^String$/.test(type)) return '""';
  if (/^[uif](8|16|32|64|128|size)$/.test(type)) return /^f/.test(type) ? '0.0' : '0';
  return 'section';
}

/**
 * Fields of `name` merged with their defaults. `others` are more source
 * texts searched for `let d = Type::default()` bindings and helper fns.
 */
export function configTable(src, name, others = []) {
  const fields = structFields(src, name);
  if (!fields) return null;
  const all = [src, ...others];
  const def = defaults(src, name);
  const implM = new RegExp(`impl Default for ${name}[\\s\\S]*?let (\\w+) = (\\w+)::default\\(\\);`).exec(src);
  const derived = new RegExp(`#\\[derive\\([^)]*\\bDefault\\b[^)]*\\)\\][\\s\\S]{0,80}pub struct ${name}\\b`).test(src);
  const resolve = (raw, type) => {
    if (raw == null) return null;
    let e = raw.trim();
    if (implM && e.startsWith(implM[1] + '.')) {
      const field = e.slice(implM[1].length + 1);
      for (const t of all) {
        const d = defaults(t, implM[2]);
        if (d && d[field] != null) return resolve(d[field], type);
      }
    }
    const call = e.match(/^([a-z_][a-z0-9_]*)\(\)$/);
    if (call) for (const t of all) {
      const v = fnValue(t, call[1]);
      if (v != null) return resolve(v, type);
    }
    const cst = e.match(/^([A-Z][A-Z0-9_]+)$/);
    if (cst) for (const t of all) {
      const m = new RegExp(`const ${cst[1]}\\s*:[^=]+=\\s*([^;]+);`).exec(t);
      if (m) return resolve(m[1], type);
    }
    return e;
  };
  return fields.map((f) => {
    let raw = def ? def[f.name] : undefined;
    if (raw === undefined && f.serdeDefault) raw = fnValue(src, f.serdeDefault);
    raw = resolve(raw, f.type);
    let value = displayValue(raw, f.type);
    if (value == null) value = derived || f.serdeDefault === '' ? typeDefault(f.type) : /^Option</.test(f.type) ? 'unset' : 'required';
    if (value === 'section' && /^[A-Z]\w+$/.test(f.type)) {
      for (const t of all) {
        const em = new RegExp(`pub enum ${f.type}\\s*\\{[^}]*?#\\[default\\]\\s*(?:///[^\\n]*\\n\\s*)*([A-Z]\\w*)`).exec(t);
        if (em) value = `"${em[1].replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase()}"`;
      }
    }
    const arr = typeof raw === 'string' && raw.match(/^crate::\w+::([A-Z_]+)\s*\.iter\(\)/);
    if (arr) {
      for (const t of all) {
        const m = new RegExp(`const ${arr[1]}\\s*:[^=]+=\\s*&?\\[([^\\]]*)\\]`).exec(t);
        if (m) value = `[${m[1].split(',').map((x) => x.trim()).filter(Boolean).join(', ')}]`;
      }
    }
    return { ...f, raw, value };
  });
}

/** `("rule", 1.5)` pairs inside a function body, for the evidence weights. */
export function rulePairs(src, fn) {
  const m = new RegExp(`fn ${fn}\\(\\)[^{]*\\{`).exec(src);
  if (!m) return [];
  const s = m.index + m[0].length - 1;
  const body = src.slice(s, balancedEnd(src, s));
  return [...body.matchAll(/\("([a-z]+\.[a-z_]+)",\s*([\d.]+)\)/g)].map((x) => ({ rule: x[1], llr: +x[2] }));
}

/** Rule ids with their summary format strings, scanned from a detector file. */
export function ruleSummaries(src) {
  const lines = src.split('\n');
  const out = [];
  lines.forEach((l, i) => {
    const m = l.match(/^\s*"([a-z]+\.[a-z_]+)",\s*$/);
    if (!m) return;
    const blk = lines.slice(i + 1, i + 14).join(' ').replace(/\s+/g, ' ');
    const fm = blk.match(/format!\(\s*"([^"]*)"/);
    out.push({ rule: m[1], summary: fm ? fm[1] : null });
  });
  return out;
}
