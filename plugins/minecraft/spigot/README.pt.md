<p align="center"><img src="../../docs/art/headers/spigot.svg" alt="Minecraft: Spigot and Bukkit" width="100%"></p>

# Valkyr: Minecraft: Spigot and Bukkit

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Apenas API Bukkit e Spigot, então roda em Spigot, Paper, Purpur e outros forks. O repositório principal também traz um plugin específico para Paper.

<img src="../../docs/art/icons/platform-java.svg" width="20" height="20" alt=""> Método: Bukkit API plugin (also loads on Paper and forks)  
<img src="../../docs/art/icons/cat-minecraft.svg" width="20" height="20" alt=""> Categoria: Minecraft Java e Bedrock  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Não testado em servidor real (job de CI configurado)**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `minecraft/spigot`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `plugins/`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `plugins/Valkyr/valkyr.properties`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- Spigot or a fork 1.16 ou superior
- Java 17

## Instalação

1. Obtenha a pasta `minecraft/spigot` deste repositório (ou compile: `gradle build`).
2. Instale `minecraft/spigot/build/libs/valkyr-spigot-0.1.0.jar` em `plugins/` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `plugins/Valkyr/valkyr.properties`.
4. Edite `plugins/Valkyr/valkyr.properties`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`plugins/Valkyr/valkyr.properties`

| Opção | Padrão | Significado |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Endereço do servidor Valkyr. |
| `api_key` | `change-me` | Chave de ingest (Bearer) do servidor Valkyr. |
| `signing_secret` | `(empty)` | Se definido, toda requisição leva o header Valkyr-Signature HMAC-SHA256. |
| `match_id` | `default` | Nome da partida Valkyr em que este servidor reporta. Use um por servidor ou rodada. |
| `batch_size` | `50` | Eventos por requisição. |
| `flush_interval_ms` | `500` | Maior espera antes de enviar um lote parcial. |
| `frame_hz` | `4` | Ticks de movimento por jogador por segundo. |
| `max_events_per_second` | `60` | Limite por jogador de eventos que não são movimento. |
| `max_queue` | `5000` | Fila limitada; os eventos mais antigos são descartados e contados quando enche. |
| `max_attempts` | `5` | Tentativas para erros de rede, 429 e 5xx (nunca para outros 4xx). |
| `retry_base_ms` | `500` | Atraso da primeira nova tentativa, dobra a cada tentativa. |
| `timeout_ms` | `5000` | Timeout HTTP. |
| `poll_interval_ms` | `2000` | Frequência de consulta do feed de ações de veredito. |
| `min_action` | `review` | Menor ação de veredito executada: log, review, shadow_queue, kick, restrict, ban. |
| `enforce` | `false` | false: apenas registrar e avisar admins. true: aplicar expulsões e bans. |
| `allow_ban` | `false` | false: veredito de ban vira expulsão. true: bane. |
| `restrict_minutes` | `1440` | Duração do ban temporário de um veredito restrict. |
| `ping_warn_ms` | `250` | Ping acima disto é reportado como sinal de qualidade de conexão. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimento com taxa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Tiros, acertos e dano
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Abates e mortes
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economia e inventário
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
- **Assinatura rejeitada depois de um tempo** O relógio do servidor desviou mais de cinco minutos do servidor Valkyr. Ative a sincronização de horário (NTP) nas duas máquinas.
- **Vereditos aparecem no log mas ninguém é expulso** `enforce` está desligado (padrão) ou o veredito está abaixo de `min_action`. Ligue `enforce` depois de revisar o log.
- **Um veredito de ban apenas expulsou o jogador** Isso é `allow_ban=false`, o padrão seguro. Use `allow_ban=true` quando confiar no motor no seu servidor.
- **O plugin não carrega** Confira os requisitos acima (versões do loader e do jogo) e leia o primeiro erro no console: ele cita a dependência que falta.
- **Muitos eventos ou CPU alta** Reduza `frame_hz` (4 já é bastante) ou aumente `batch_size`. A fila é limitada e descarta os eventos mais antigos em vez de travar o jogo.

## Limitações

- Somente no servidor: nada é instalado nem lido nas máquinas dos jogadores.
- Vereditos só são registrados até ligar enforce (padrão desligado).
- Bans usam o comando admin do próprio jogo; com allow_ban desligado viram expulsões.

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Não testado em servidor real (job de CI configurado)
