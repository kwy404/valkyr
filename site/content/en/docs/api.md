---
title: HTTP API
description: The valkyr-server v1 HTTP API, generated from docs/openapi.json: every endpoint, its role, fields, responses and ready to paste examples.
---

valkyr-server speaks JSON over HTTP on `127.0.0.1:7420` by default. Every request except `/v1/health` needs `Authorization: Bearer <key>`, and every key has roles (see [Configuration](doc:configuration#api-keys)). The reference below is generated from `docs/openapi.json`, which the server's test suite checks against the real routes.

::: note Conventions
Players are numeric ids chosen by your game. Times are milliseconds. Writes accept an `Idempotency-Key` header, so a retried request is applied once. Errors come back as `{"error": {"code": "...", "message": "..."}}` with a stable code, and a `Retry-After` header when you are rate limited.
:::

## Command line

The same binary talks to a running server for review tasks:

@gen cli

@gen api
