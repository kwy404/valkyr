<p align="center"><img src="../../docs/art/headers/fivem-rp-store.svg" alt="GTA V roleplay database (FiveM, ESX, QBCore, vRP)" width="100%"></p>

# Valkyr: GTA V roleplay database (FiveM, ESX, QBCore, vRP)

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Um complemento opcional do fivem-rp: guarda o cache de banimentos e o cache de confiança no banco que o servidor já usa (MySQL ou MariaDB pela convar do oxmysql), com migrations SQL legíveis. Sem ele, ou sem banco, o fivem-rp funciona como antes.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Método: Optional JS resource using the Kastor ORM  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> Categoria: Roleplay  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Sintaxe ou compilação verificada localmente**

## Feito com Kastor
O armazenamento usa o [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 no npm), o ORM TypeScript do mesmo autor, com schema em TypeScript simples e migrations SQL legíveis. É opcional.

Frameworks: `ESX`, `QBCore`, `vRP`, `MySQL`, `MariaDB`, `Kastor`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-store (add `ensure valkyr-store` before `ensure valkyr-rp`, then run `npm install` inside the folder)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- FiveM server build 6000 ou superior
- valkyr-rp (fivem-rp) installed
- Node 22 runtime (FiveM node_version 22)
- A MySQL or MariaDB database is optional

## Instalação

1. Obtenha a pasta `roleplay/fivem-rp-store` deste repositório.
2. Instale `roleplay/fivem-rp-store` em `resources/[valkyr]/valkyr-store (add 'ensure valkyr-store' before 'ensure valkyr-rp', then run 'npm install' inside the folder)` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`.
4. Edite `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`

| Opção | Padrão | Significado |
|---|---|---|
| `valkyr_store_url` | `(mysql_connection_string)` | String de conexão do store. Vazia, usa a convar mysql_connection_string do oxmysql, nos dois formatos. |
| `exports` | `AddBan, PeekBan, ActiveBan, RemoveBan, SaveTrust, GetTrust, QueuePush, QueueTake, QueueDone` | Exports de servidor do valkyr-store. O fivem-rp os chama quando o resource está iniciado e os ignora caso contrário. |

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
- A fila offline está disponível para código Node pelo SDK. O cliente Lua do fivem-rp não a usa, apenas os caches de banimento e confiança são ligados.

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Sintaxe ou compilação verificada localmente
