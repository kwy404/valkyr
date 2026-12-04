# Translating the valkyr site

The site is built by `node scripts/build-site.mjs` into `docs/`. Every word a
visitor reads comes from one of two places:

| What | Where |
| --- | --- |
| Interface strings (landing page, header, footer, buttons, labels) | `site/i18n/<lang>.json` |
| Documentation prose | `site/content/<lang>/docs/<slug>.md` |

Templates never hold text. If you find an English word in a template, it is a
bug: add a key to `en.json` and use it.

## Languages

| Code | URL prefix | File |
| --- | --- | --- |
| en | `/` | `en.json` (source of truth) |
| pt | `/pt/` | `pt.json` |
| es | `/es/` | `es.json` |
| ja | `/ja/` | `ja.json` |

`pt.json`, `es.json` and `ja.json` start as copies of `en.json` with
`"_meta": { "untranslated": true }`.

## Translating interface strings

1. Open `site/i18n/<lang>.json`.
2. Translate the values. Keep every key exactly as it is.
3. Keep every `{placeholder}` (for example `{count}` or `{name}`) untouched,
   in whatever position reads naturally in your language.
4. Keep inline `<code>` and `<b>` tags if a value has them.
5. When the whole file is done, set `"untranslated": false` in `_meta`.

A key missing from your file falls back to English, so partial work is safe
to commit.

## Translating documentation

1. Copy `site/content/en/docs/<slug>.md` to `site/content/<lang>/docs/<slug>.md`.
2. Translate the front matter `title` and `description` and the body.
3. Do not translate code blocks, config keys, endpoint paths or `@gen` and
   `@include` lines: the build fills those from the source code.
4. Keep the file name (the slug) in English so links keep working.

A page without a translation is built from the English file and shows a short
"not translated yet" notice.

Per-game guides come from `docs/integrations-site.json`, which already holds
text for all four languages. Fix those in the integrations repository.

## Style rules

- Plain ASCII punctuation in English. No em or en dashes. Use a comma, a colon
  or a new sentence instead.
- No emoji.
- Braces `{` and `}` in prose must sit inside backticks, because the page
  script reads `{expr}` in text as an expression. The build refuses pages that
  break this rule.
- Keep titles under 60 characters and descriptions under 155 characters, so
  search results do not cut them.

## Checking your work

```sh
node scripts/build-site.mjs           # build docs/
node scripts/build-site.mjs --check   # fail if docs/ is out of date
node scripts/serve.mjs 4173           # preview at http://127.0.0.1:4173/valkyr/
```

Then open your language from the globe menu in the header.
