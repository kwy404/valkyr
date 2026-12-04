<p align="center"><img src="../../docs/art/headers/quake3.svg" alt="Quake III Arena and ioquake3 mods" width="100%"></p>

# Valkyr: Quake III Arena and ioquake3 mods

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Lê o games.log, converte conexões, abates e chat em eventos e aplica vereditos por RCON. Nada é instalado no jogo.

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> Método: log tailer with RCON verdicts (preset quake3)  
<img src="../../docs/art/icons/cat-source.svg" width="20" height="20" alt=""> Categoria: Source, GoldSrc e atiradores clássicos  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Testes passam localmente**

Also: ARK: Survival Evolved and Ascended.

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/logtail`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can read the log file`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `logtail.example.json copied to logtail.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- Python 3.8 ou superior
- g_log set to a file and an rconpassword on the game server

## Instalação

1. Obtenha a pasta `leagues/logtail` deste repositório (ou compile: `python -m unittest discover -s tests`).
2. Instale `leagues/logtail` em `any machine that can read the log file` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `logtail.example.json copied to logtail.json`.
4. Edite `logtail.example.json copied to logtail.json`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`logtail.example.json copied to logtail.json`

| Opção | Padrão | Significado |
|---|---|---|
| `preset` | `quake3` | Regras e estilo de RCON embutidos: quake3 ou ark. Você também pode dar sua própria lista `rules` de {regex, type}. |
| `log_file` | `(required)` | O log do servidor a seguir (games.log no ioquake3). |
| `rcon.host / port / password / kind` | `127.0.0.1 / 27960 / - / from preset` | Onde os vereditos são aplicados: RCON quake (UDP) ou source (TCP). Modelos de comando: `kick`, `ban`. |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Abates e mortes
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volume de chat para sinais de spam (o texto nunca sai do servidor)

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

- Somente no servidor: nada é instalado nem lido nas máquinas dos jogadores.
- Baseado em log do servidor e RCON: sem posições nem mira, apenas o que o log imprime.
- Vereditos só são registrados até ligar enforce (padrão desligado).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Testes passam localmente
