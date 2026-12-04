<p align="center"><img src="../../docs/art/headers/valkyr-store.svg" alt="Node store (Kastor ORM)" width="100%"></p>

# Valkyr: Node store (Kastor ORM)

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Um armazenamento opcional para o SDK Node: cache de banimentos, cache de confiança e fila offline com schema Kastor e migrations legíveis. Cai para memória, com uma linha de log clara, quando não há banco.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Método: npm package, optional Kastor ORM backend  
<img src="../../docs/art/icons/cat-sdk.svg" width="20" height="20" alt=""> Categoria: SDKs  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Testes passam localmente**

## Feito com Kastor
O armazenamento usa o [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 no npm), o ORM TypeScript do mesmo autor, com schema em TypeScript simples e migrations SQL legíveis. É opcional.

Frameworks: `Kastor`, `MySQL`, `MariaDB`, `Postgres`, `SQLite`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `sdk/node-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `your project: npm install ./sdk/node-store`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `options object passed to createStore()`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- Node.js 18.18 ou superior
- kastor-orm 0.2.0 and a driver (mysql2, pg or better-sqlite3) only when you want a database

## Instalação

1. Obtenha a pasta `sdk/node-store` deste repositório (ou compile: `npm test`).
2. Instale `sdk/node-store` em `your project: npm install ./sdk/node-store` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `options object passed to createStore()`.
4. Edite `options object passed to createStore()`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`options object passed to createStore()`

| Opção | Padrão | Significado |
|---|---|---|
| `url` | `(none)` | String de conexão: mysql://, mariadb://, postgres://, sqlite:caminho ou no estilo do oxmysql. Vazio significa só memória. |
| `adapter` | `(none)` | Um adaptador Kastor criado por você. Tem prioridade sobre url. |
| `migrate` | `true` | Aplica as migrations SQL do pacote ao iniciar. |
| `maxQueueRows` | `2000` | Limite de lotes na fila, os mais antigos caem primeiro. |
| `queueTtlMs` | `600000` | Lotes mais velhos que isso são descartados em vez de reenviados. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Abates e mortes
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping e perda de pacotes

## Ações de veredito

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: registrar
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: marcar para revisão
- <img src="../../docs/art/icons/action-shadow_queue.svg" width="20" height="20" alt=""> `shadow_queue`: fila sombra (marcar ou mover para outro bucket)
- <img src="../../docs/art/icons/action-kick.svg" width="20" height="20" alt=""> `kick`: expulsar
- <img src="../../docs/art/icons/action-restrict.svg" width="20" height="20" alt=""> `restrict`: ban temporário
- <img src="../../docs/art/icons/action-ban.svg" width="20" height="20" alt=""> `ban`: ban (somente com allow_ban ligado, senão expulsa)

## Verificar o funcionamento

1. Procure uma linha `[Valkyr]` no console do servidor ao iniciar.
2. Entre com uma conta de teste e se mova: `GET <base_url>/v1/health` deve responder, e o match id da sua configuração deve aparecer no log do servidor Valkyr com eventos aceitos.
3. Ligue `enforce` somente depois que os vereditos vistos no log forem os esperados.

## Problemas comuns

- **Nada aparece no Valkyr** Confira `base_url` (alcançável pelo servidor do jogo, sem barra final) e se o servidor Valkyr está rodando. Veja requisições falhas no console do jogo.
- **HTTP 401 ou 403** A `api_key` não confere com a chave de ingest do servidor Valkyr, ou `signing_secret` difere do servidor. Copie os dois de novo sem espaços.
- **Assinatura rejeitada depois de um tempo** O relógio do servidor desviou mais de cinco minutos do servidor Valkyr. Ative a sincronização de horário (NTP) nas duas máquinas.
- **Vereditos aparecem no log mas ninguém é expulso** `enforce` está desligado (padrão) ou o veredito está abaixo de `min_action`. Ligue `enforce` depois de revisar o log.
- **Um veredito de ban apenas expulsou o jogador** Isso é `allow_ban=false`, o padrão seguro. Use `allow_ban=true` quando confiar no motor no seu servidor.
- **O plugin não carrega** Confira os requisitos acima (versões do loader e do jogo) e leia o primeiro erro no console: ele cita a dependência que falta.
- **Muitos eventos ou CPU alta** Reduza `frame_hz` (4 já é bastante) ou aumente `batch_size`. A fila é limitada e descarta os eventos mais antigos em vez de travar o jogo.

## Limitações

- O caminho SQLite é testado em um banco real. Os adaptadores MySQL, MariaDB e Postgres e suas migrations são gerados e revisados, mas não foram executados em um servidor real.

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Testes passam localmente
