<p align="center"><img src="../../docs/art/headers/league-webhook.svg" alt="Private leagues and tournaments" width="100%"></p>

# Valkyr: Private leagues and tournaments

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Seu servidor de partidas envia pequenos eventos JSON para cá. O adaptador mantém uma partida Valkyr por partida da liga, confere listas no modo torneio, encaminha vereditos para seu webhook admin e envia alertas ao Discord.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Método: webhook adapter (Node, zero dependencies)  
<img src="../../docs/art/icons/cat-league.svg" width="20" height="20" alt=""> Categoria: Ligas e torneios  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Testes passam localmente**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/match-webhook`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine your match servers can reach`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `league.example.json copied to league.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- Node.js 18 ou superior

## Instalação

1. Obtenha a pasta `leagues/match-webhook` deste repositório (ou compile: `npm test`).
2. Instale `leagues/match-webhook` em `any machine your match servers can reach` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `league.example.json copied to league.json`.
4. Edite `league.example.json copied to league.json`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`league.example.json copied to league.json`

| Opção | Padrão | Significado |
|---|---|---|
| `listen.host / listen.port` | `127.0.0.1 / 7430` | Onde o adaptador escuta. Coloque um proxy TLS na frente se os servidores de partida forem remotos. |
| `valkyr.*` | `see table above` | Opções de conexão (base_url, api_key, signing_secret, min_action, enforce, frame_hz). |
| `hook_secret` | `(empty)` | Se definido, todo POST em /hook/<matchId> precisa de X-League-Signature: t=<ms>,v1=<hmac>, montado como o Valkyr-Signature. |
| `actions_webhook` | `(empty)` | Endpoint admin do seu servidor de partidas. Recebe {match, player, action, reason, enforce} para kick, restrict e ban. |
| `discord_webhook / locale` | `(empty) / pt` | Alertas no Discord para vereditos, violações de lista e fim de partida. Idiomas: pt, en, es, ja. |
| `tournament.enabled / rosters / lock_roster / forfeit_on_ban` | `false` | Modo torneio: listas de jogadores por partida (alerta quando outro entra) e controle opcional de W.O. após veredito de ban. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimento com taxa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Tiros, acertos e dano
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Abates e mortes
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economia e inventário
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volume de chat para sinais de spam (o texto nunca sai do servidor)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping e perda de pacotes
- <img src="../../docs/art/icons/event-roster.svg" width="20" height="20" alt=""> Lista de jogadores do torneio e ciclo da partida
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Alertas por webhook do Discord (português por padrão)

## Ações de veredito

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: registrar
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: marcar para revisão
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

- Vereditos só são registrados até ligar enforce (padrão desligado).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Testes passam localmente
