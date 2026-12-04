---
title: API HTTP
description: A API HTTP v1 do valkyr-server, gerada a partir de docs/openapi.json: cada endpoint, seu papel, campos, respostas e exemplos prontos para colar.
---

O valkyr-server fala JSON via HTTP em `127.0.0.1:7420` por padrão. Toda requisição, exceto `/v1/health`, precisa de `Authorization: Bearer <key>`, e toda chave tem papéis (veja [Configuração](doc:configuration#api-keys)). A referência abaixo é gerada a partir de `docs/openapi.json`, que a suíte de testes do servidor confere contra as rotas reais.

::: note Convenções
Jogadores são ids numéricos escolhidos pelo seu jogo. Tempos são em milissegundos. Escritas aceitam um header `Idempotency-Key`, então uma requisição repetida é aplicada uma única vez. Erros voltam como `{"error": {"code": "...", "message": "..."}}` com um código estável, e com um header `Retry-After` quando você atinge o rate limit.
:::

## Linha de comando

O mesmo binário conversa com um servidor em execução para tarefas de revisão:

@gen cli

@gen api
