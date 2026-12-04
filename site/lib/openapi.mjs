// Generates the HTTP API reference from docs/openapi.json at build time:
// one block per operation (method, path, role, parameters, body fields,
// responses, examples in curl, JavaScript, Python and C#), the webhooks and
// the schemas. Labels come from the strings file through `t`.
import { escHtml as esc, inline as mdInline } from './md.mjs';

// Descriptions come from docs/openapi.json. JSON shapes written there
// without backticks are put in code, so Voodoo.js never reads them as
// expressions. A name glued to the braces (a metric label set such as
// valkyr_flags_total{rule}) goes into the same code span.
const inline = (text) =>
  mdInline(
    String(text || '')
      .split('`')
      .map((part, i) => (i % 2 ? part : part.replace(/(?:[A-Za-z_][\w.]*)?{(?:[^{}]|{[^{}]*})*}/g, (m) => '`' + m + '`')))
      .join('`'),
  );

const BASE = 'http://127.0.0.1:7420';

export function createApi(spec) {
  const resolve = (s) => {
    let guard = 0;
    while (s && s.$ref && guard++ < 20) s = spec.components.schemas[s.$ref.split('/').pop()];
    return s || {};
  };
  const refName = (s) => (s && s.$ref ? s.$ref.split('/').pop() : null);

  function example(schema, depth = 0) {
    const s0 = schema || {};
    if (s0.example !== undefined) return s0.example;
    const s = resolve(s0);
    if (s.example !== undefined) return s.example;
    if (Array.isArray(s.examples) && s.examples.length) return s.examples[0];
    if (s.const !== undefined) return s.const;
    if (s.default !== undefined) return s.default;
    if (s.enum) return s.enum[0];
    if (depth > 5) return null;
    if (s.oneOf || s.anyOf) return example((s.oneOf || s.anyOf)[0], depth + 1);
    if (s.allOf) {
      const out = {};
      for (const part of s.allOf) Object.assign(out, example(part, depth + 1) || {});
      return out;
    }
    const type = Array.isArray(s.type) ? s.type.find((x) => x !== 'null') : s.type;
    if (type === 'object' || s.properties) {
      const out = {};
      const req = new Set(s.required || []);
      const props = Object.entries(s.properties || {});
      for (const [k, v] of props) if (req.has(k) || props.length <= 6) out[k] = example(v, depth + 1);
      return out;
    }
    if (type === 'array') return [example(s.items, depth + 1)];
    if (type === 'integer') return s.minimum && s.minimum > 0 ? s.minimum : 0;
    if (type === 'number') return 0.5;
    if (type === 'boolean') return false;
    if (type === 'string') {
      if (s.pattern && /\^evt_/.test(s.pattern)) return 'evt_0123456789abcdef0123456789abcdef';
      if (s.format === 'hex32' || /\{64\}/.test(s.pattern || '')) return '00'.repeat(32);
      return 'string';
    }
    return null;
  }

  function typeLabel(s0) {
    const name = refName(s0);
    if (name) return name;
    const s = s0 || {};
    if (s.const !== undefined) return JSON.stringify(s.const);
    if (s.enum) return s.enum.map((x) => JSON.stringify(x)).join(' | ');
    if (s.oneOf || s.anyOf) return (s.oneOf || s.anyOf).map(typeLabel).join(' | ');
    if (s.allOf) return s.allOf.map(typeLabel).join(' & ');
    let type = Array.isArray(s.type) ? s.type.filter((x) => x !== 'null').join(' | ') + (s.type.includes('null') ? ' | null' : '') : s.type || 'any';
    if (type === 'array') type = `${typeLabel(s.items)}[]`;
    if (s.format && !/^u?int\d+$/.test(s.format)) type += ` (${s.format})`;
    else if (s.format) type = s.format;
    return type;
  }

  const schemaLink = (s) => {
    const n = refName(s) || (s && s.items && refName(s.items));
    const label = esc(typeLabel(s));
    return n && spec.components.schemas[n] ? `<a href="#schema-${n.toLowerCase()}"><code>${label}</code></a>` : `<code>${label}</code>`;
  };

  function fieldsTable(schema, t) {
    const s = resolve(schema);
    const merged = { properties: {}, required: [] };
    for (const part of s.allOf ? s.allOf.map(resolve) : [s]) {
      Object.assign(merged.properties, part.properties || {});
      merged.required.push(...(part.required || []));
    }
    const props = Object.entries(merged.properties);
    if (!props.length) return '';
    const req = new Set(merged.required);
    return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('api.fields'))}"><table class="fields"><thead><tr><th>${t('api.field')}</th><th>${t('api.type')}</th><th>${t('api.description')}</th></tr></thead><tbody>${props
      .map(([k, v]) => {
        const r = resolve(v);
        const desc = v.description || r.description || '';
        return `<tr><td><code>${esc(k)}</code>${req.has(k) ? ` <span class="req">${t('api.required')}</span>` : ''}</td><td>${schemaLink(v)}</td><td>${inline(desc)}</td></tr>`;
      })
      .join('')}</tbody></table></div>`;
  }

  function samplePath(path, params) {
    return path.replace(/\{([^}]+)\}/g, (_, name) => {
      const p = params.find((x) => x.name === name);
      const ex = p && (p.example !== undefined ? p.example : p.schema && p.schema.example);
      if (ex !== undefined) return ex;
      if (/player/.test(name)) return '7';
      if (/match/.test(name)) return 'match-1';
      if (/case/.test(name)) return '1';
      if (/session/.test(name)) return 's_0123';
      if (p && p.schema && /integer/.test(p.schema.type)) return '1';
      return name;
    });
  }

  function samples(method, path, op, role) {
    const params = op.parameters || [];
    const query = params.filter((p) => p.in === 'query' && p.required).map((p) => `${p.name}=${p.example ?? (p.schema && p.schema.example) ?? 1}`);
    const url = BASE + samplePath(path, params) + (query.length ? `?${query.join('&')}` : '');
    const bodyContent = op.requestBody && op.requestBody.content && op.requestBody.content['application/json'];
    const body = bodyContent ? (bodyContent.example !== undefined ? bodyContent.example : example(bodyContent.schema)) : null;
    const json = body !== null && body !== undefined ? JSON.stringify(body, null, 2) : null;
    const auth = op.security && op.security.length && Object.keys(op.security[0] || {}).length;
    const M = method.toUpperCase();
    const curl = [`curl${M === 'GET' ? '' : ` -X ${M}`} ${url}`];
    if (auth) curl.push(`  -H "Authorization: Bearer $VALKYR_KEY"`);
    if (json) curl.push(`  -H "Content-Type: application/json"`, `  -d '${JSON.stringify(body)}'`);
    const js = [
      `const res = await fetch("${url}", {`,
      `  method: "${M}",`,
      `  headers: {${auth ? ' Authorization: `Bearer ${process.env.VALKYR_KEY}`' : ''}${json ? `${auth ? ',' : ''} "Content-Type": "application/json"` : ''} },`,
      ...(json ? [`  body: JSON.stringify(${json.replace(/\n/g, '\n  ')}),`] : []),
      `});`,
      `console.log(res.status, await res.text());`,
    ];
    const py = [
      'import json, os, urllib.request',
      '',
      ...(json ? [`body = json.dumps(${json.replace(/\btrue\b/g, 'True').replace(/\bfalse\b/g, 'False').replace(/\bnull\b/g, 'None')}).encode()`] : []),
      `req = urllib.request.Request("${url}", method="${M}"${json ? ', data=body' : ''})`,
      ...(auth ? ['req.add_header("Authorization", "Bearer " + os.environ["VALKYR_KEY"])'] : []),
      ...(json ? ['req.add_header("Content-Type", "application/json")'] : []),
      'with urllib.request.urlopen(req) as res:',
      '    print(res.status, res.read().decode())',
    ];
    const cs = [
      'using var http = new HttpClient();',
      `var req = new HttpRequestMessage(HttpMethod.${M[0] + M.slice(1).toLowerCase()}, "${url}");`,
      ...(auth ? ['req.Headers.Authorization = new AuthenticationHeaderValue("Bearer", Environment.GetEnvironmentVariable("VALKYR_KEY"));'] : []),
      ...(json ? [`req.Content = new StringContent(${JSON.stringify(JSON.stringify(body))}, Encoding.UTF8, "application/json");`] : []),
      'var res = await http.SendAsync(req);',
      'Console.WriteLine($"{(int)res.StatusCode} {await res.Content.ReadAsStringAsync()}");',
    ];
    return [
      { label: 'curl', lang: 'bash', code: curl.join(' \\\n') },
      { label: 'JavaScript', lang: 'js', code: js.join('\n') },
      { label: 'Python', lang: 'python', code: py.join('\n') },
      { label: 'C#', lang: 'csharp', code: cs.join('\n') },
    ];
  }

  /** Full reference. `codeTabs(tabs, title)` renders a tabbed code window. */
  function reference(t, codeTabs) {
    const tags = (spec.tags || []).map((x) => x.name);
    const byTag = new Map(tags.map((x) => [x, []]));
    for (const [path, item] of Object.entries(spec.paths || {})) {
      for (const [method, op] of Object.entries(item)) {
        if (!['get', 'post', 'put', 'patch', 'delete'].includes(method)) continue;
        const tag = (op.tags && op.tags[0]) || 'other';
        if (!byTag.has(tag)) byTag.set(tag, []);
        byTag.get(tag).push({ path, method, op });
      }
    }
    const toc = [];
    const html = [];
    const lead = spec.info && spec.info.description ? `<div class="api-intro">${inline(spec.info.description)}</div>` : '';
    html.push(lead);
    for (const [tag, ops] of byTag) {
      if (!ops.length) continue;
      const tagInfo = (spec.tags || []).find((x) => x.name === tag) || {};
      const tid = `tag-${tag}`;
      const label = t(`api.tag.${tag}`, tag);
      toc.push({ level: 2, id: tid, text: label });
      html.push(`<h2 id="${tid}">${esc(label)}<a class="anchor" href="#${tid}" aria-hidden="true" tabindex="-1">#</a></h2>`);
      if (tagInfo.description) html.push(`<p>${inline(tagInfo.description)}</p>`);
      for (const { path, method, op } of ops) {
        const id = `op-${(op.operationId || method + path).replace(/[^A-Za-z0-9]+/g, '-').toLowerCase()}`;
        toc.push({ level: 3, id, text: op.summary || `${method.toUpperCase()} ${path}` });
        const role = op['x-valkyr-role'];
        const params = op.parameters || [];
        const parts = [];
        parts.push(`<div class="op-head"><span class="method m-${method}">${method.toUpperCase()}</span><code class="op-path">${esc(path).replace(/\{([^}]+)\}/g, '<span class="pp">{$1}</span>')}</code>${role ? `<span class="role">${t('api.role')}: <code>${esc(role)}</code></span>` : ''}${op['x-valkyr-status'] ? `<span class="role">${esc(op['x-valkyr-status'])}</span>` : ''}</div>`);
        if (op.description) parts.push(`<p>${inline(op.description)}</p>`);
        if (params.length) {
          parts.push(`<h4>${t('api.parameters')}</h4><div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('api.parameters'))}"><table class="fields"><thead><tr><th>${t('api.name')}</th><th>${t('api.in')}</th><th>${t('api.type')}</th><th>${t('api.description')}</th></tr></thead><tbody>${params
            .map((p) => `<tr><td><code>${esc(p.name)}</code>${p.required ? ` <span class="req">${t('api.required')}</span>` : ''}</td><td>${esc(p.in)}</td><td>${schemaLink(p.schema || {})}</td><td>${inline(p.description || '')}</td></tr>`)
            .join('')}</tbody></table></div>`);
        }
        const body = op.requestBody && op.requestBody.content && op.requestBody.content['application/json'];
        if (body) {
          parts.push(`<h4>${t('api.body')} ${schemaLink(body.schema)}</h4>`);
          parts.push(fieldsTable(body.schema, t));
        }
        const resp = Object.entries(op.responses || {});
        if (resp.length) {
          parts.push(`<h4>${t('api.responses')}</h4><ul class="responses">${resp
            .map(([code, r]) => {
              const c = r.content && r.content['application/json'];
              return `<li><span class="vk-status s${code[0]}">${esc(code)}</span> ${inline(r.description || '')}${c && c.schema ? ` ${schemaLink(c.schema)}` : ''}</li>`;
            })
            .join('')}</ul>`);
        }
        const okResp = resp.find(([code]) => /^2/.test(code));
        const okSchema = okResp && okResp[1].content && okResp[1].content['application/json'];
        const tabs = samples(method, path, op, role);
        if (okSchema && okSchema.schema) {
          const ex = okSchema.example !== undefined ? okSchema.example : example(okSchema.schema);
          if (ex !== null && ex !== undefined) tabs.push({ label: t('api.response'), lang: 'json', code: JSON.stringify(ex, null, 2) });
        }
        parts.push(codeTabs(tabs, `${method.toUpperCase()} ${path}`));
        html.push(`<section class="op" id="${id}" aria-labelledby="${id}-h"><h3 id="${id}-h">${esc(op.summary || path)}<a class="anchor" href="#${id}" aria-hidden="true" tabindex="-1">#</a></h3>${parts.join('\n')}</section>`);
      }
    }
    // Webhooks.
    const hooks = Object.entries(spec.webhooks || {});
    if (hooks.length) {
      toc.push({ level: 2, id: 'webhooks', text: t('api.webhooks') });
      html.push(`<h2 id="webhooks">${t('api.webhooks')}<a class="anchor" href="#webhooks" aria-hidden="true" tabindex="-1">#</a></h2><p>${t('api.webhooksLead')}</p>`);
      for (const [name, item] of hooks) {
        const op = item.post || Object.values(item)[0];
        const id = `hook-${name.replace(/[^a-z0-9]+/gi, '-')}`;
        toc.push({ level: 3, id, text: name });
        const body = op.requestBody && op.requestBody.content && op.requestBody.content['application/json'];
        const ex = body ? (body.example !== undefined ? body.example : example(body.schema)) : null;
        html.push(`<section class="op" id="${id}"><h3>${esc(name)}<a class="anchor" href="#${id}" aria-hidden="true" tabindex="-1">#</a></h3><p>${inline(op.description || op.summary || '')}</p>${ex ? codeTabs([{ label: 'JSON', lang: 'json', code: JSON.stringify(ex, null, 2) }], `POST ${t('api.yourEndpoint')}`) : ''}</section>`);
      }
    }
    // Schemas.
    const schemas = Object.entries(spec.components.schemas || {});
    toc.push({ level: 2, id: 'schemas', text: t('api.schemas') });
    html.push(`<h2 id="schemas">${t('api.schemas')}<a class="anchor" href="#schemas" aria-hidden="true" tabindex="-1">#</a></h2>`);
    html.push('<div class="schemas">');
    for (const [name, s] of schemas) {
      const id = `schema-${name.toLowerCase()}`;
      const fields = fieldsTable({ $ref: `#/components/schemas/${name}` }, t);
      const other = fields ? '' : `<p><code>${esc(typeLabel(s))}</code></p>`;
      html.push(`<details class="schema" id="${id}"><summary><code>${esc(name)}</code>${s.description ? ` <span>${inline(s.description.split('. ')[0].replace(/\.$/, ''))}</span>` : ''}</summary>${s.description ? `<p>${inline(s.description)}</p>` : ''}${fields}${other}</details>`);
    }
    html.push('</div>');
    return { html: html.join('\n'), toc };
  }

  const operations = () => {
    const out = [];
    for (const [path, item] of Object.entries(spec.paths || {})) for (const [method, op] of Object.entries(item)) if (op && op.summary) out.push({ method, path, op });
    return out;
  };

  return { reference, example, operations, resolve };
}
