<p align="center"><img src="../../docs/art/headers/amxx.svg" alt="Counter-Strike 1.6 and GoldSrc mods (AMX Mod X)" width="100%"></p>

# Valkyr: Counter-Strike 1.6 and GoldSrc mods (AMX Mod X)

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Um plugin para CS 1.6, Condition Zero, HLDM, DoD e TFC: movimento, dano, abates e chat com vereditos de kick e ban.

<img src="../../docs/art/icons/platform-pawn.svg" width="20" height="20" alt=""> Método: AMXX plugin, grip HTTP module  
<img src="../../docs/art/icons/cat-source.svg" width="20" height="20" alt=""> Categoria: Source, GoldSrc e atiradores clássicos  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Não testado em servidor real (job de CI configurado)**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `source/amxx`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `addons/amxmodx/plugins/ (add the name to plugins.ini)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `addons/amxmodx/configs/valkyr.cfg`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- AMX Mod X 1.9 ou superior
- grip module ativado in modules.ini
- ReHLDS or HLDS with Ham Sandwich

## Instalação

1. Obtenha a pasta `source/amxx` deste repositório (ou compile: `amxxpc valkyr.sma`).
2. Instale `source/amxx/scripting/valkyr.sma (compiled to valkyr.amxx)` em `addons/amxmodx/plugins/ (add the name to plugins.ini)` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `addons/amxmodx/configs/valkyr.cfg`.
4. Edite `addons/amxmodx/configs/valkyr.cfg`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`addons/amxmodx/configs/valkyr.cfg`

| Opção | Padrão | Significado |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Endereço do servidor Valkyr. |
| `api_key` | `change-me` | Chave de ingest (Bearer) do servidor Valkyr. |
| `match_id` | `default` | Nome da partida Valkyr em que este servidor reporta. Use um por servidor ou rodada. |
| `frame_hz` | `4` | Ticks de movimento por jogador por segundo. |
| `min_action` | `review` | Menor ação de veredito executada: log, review, shadow_queue, kick, restrict, ban. |
| `enforce` | `false` | false: apenas registrar e avisar admins. true: aplicar expulsões e bans. |
| `allow_ban` | `false` | false: veredito de ban vira expulsão. true: bane. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimento com taxa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Tiros, acertos e dano
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Abates e mortes
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volume de chat para sinais de spam (o texto nunca sai do servidor)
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
- **Vereditos aparecem no log mas ninguém é expulso** `enforce` está desligado (padrão) ou o veredito está abaixo de `min_action`. Ligue `enforce` depois de revisar o log.
- **Um veredito de ban apenas expulsou o jogador** Isso é `allow_ban=false`, o padrão seguro. Use `allow_ban=true` quando confiar no motor no seu servidor.
- **O plugin não carrega** Confira os requisitos acima (versões do loader e do jogo) e leia o primeiro erro no console: ele cita a dependência que falta.
- **Muitos eventos ou CPU alta** Reduza `frame_hz` (4 já é bastante) ou aumente `batch_size`. A fila é limitada e descarta os eventos mais antigos em vez de travar o jogo.

## Limitações

- Somente no servidor: nada é instalado nem lido nas máquinas dos jogadores.
- Sem primitiva HMAC nesta plataforma: Valkyr-Signature não é enviado. Use rede privada ou um relay que assina.
- Vereditos só são registrados até ligar enforce (padrão desligado).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Não testado em servidor real (job de CI configurado)
