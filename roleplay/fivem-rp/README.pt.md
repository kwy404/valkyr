<p align="center"><img src="../../docs/art/headers/fivem-rp.svg" alt="GTA V roleplay (FiveM)" width="100%"></p>

# Valkyr: GTA V roleplay (FiveM)

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

A suíte completa de proteção para roleplay no FiveM: firewall de eventos com honeypots, checagens de entidade e estado, ganchos de economia para ESX, QBCore, Qbox, ox_core e vRP, espelhamento do txAdmin e alertas em português no Discord.

<img src="../../docs/art/icons/platform-lua.svg" width="20" height="20" alt=""> Método: Lua resource with framework adapters  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> Categoria: Roleplay  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Sintaxe ou compilação verificada localmente**

## Feito com Kastor
O armazenamento usa o [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 no npm), o ORM TypeScript do mesmo autor, com schema em TypeScript simples e migrations SQL legíveis. É opcional.

Frameworks: `ESX`, `QBCore`, `Qbox`, `ox_core`, `vRP`, `vRPex`, `txAdmin`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-rp (add `ensure valkyr-rp` after your framework)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-rp/config.lua`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- FiveM server build 6000 ou superior
- One of ESX, QBCore, Qbox, ox_core, vRP, vRPex (or none: standalone)
- OneSync ativado

## Instalação

1. Obtenha a pasta `roleplay/fivem-rp` deste repositório.
2. Instale `roleplay/fivem-rp` em `resources/[valkyr]/valkyr-rp (add 'ensure valkyr-rp' after your framework)` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `resources/[valkyr]/valkyr-rp/config.lua`.
4. Edite `resources/[valkyr]/valkyr-rp/config.lua`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`resources/[valkyr]/valkyr-rp/config.lua`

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
| `locale` | `pt` | Idioma dos alertas e mensagens no jogo: pt, en, es. |
| `framework` | `auto` | Adaptador de framework: auto detecta o que está rodando, ou force um pelo nome. |
| `valkyr.*` | `see table above` | As mesmas opções de conexão e envio da tabela do SDK (url, chave, assinatura, lotes, retries, polling). |
| `local_enforce` | `false` | Aplicar expulsões localmente em achados locais fortes (honeypots, modelos proibidos) antes de um veredito Valkyr. |
| `discord.webhook` | `(empty)` | URL do webhook do Discord para alertas. Vazio desativa o Discord. |
| `firewall.events` | `{}` | Regras por evento: esquema de argumentos, taxa, cooldown, distância, papéis permitidos. Veja exemplos no config. |
| `firewall.honeypots` | `list` | Nomes de eventos que nenhum cliente honesto chama. Um acerto é sinal forte. |
| `state.blacklist` | `lists` | Veículos, objetos, peds, armas e explosões proibidos (tipos ou modelos). |
| `economy.*` | `sane caps` | Limites de ganho por evento e por minuto, teto de pagamento por emprego, taxa e quantidade de itens, itens proibidos. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimento com taxa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Tiros, acertos e dano
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Abates e mortes
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volume de chat para sinais de spam (o texto nunca sai do servidor)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping e perda de pacotes
- <img src="../../docs/art/icons/event-firewall.svg" width="20" height="20" alt=""> Firewall de eventos do servidor: esquemas, limites, distância, log de chamadas bloqueadas
- <img src="../../docs/art/icons/event-honeypot.svg" width="20" height="20" alt=""> Eventos isca que nenhum cliente honesto chama
- <img src="../../docs/art/icons/event-rp_economy.svg" width="20" height="20" alt=""> Ganchos de dinheiro, banco, itens, pagamentos de emprego e veículos: dupes, injeção, pagamentos impossíveis
- <img src="../../docs/art/icons/event-state.svg" width="20" height="20" alt=""> Checagens de estado: teleporte, noclip, godmode, vida e colete, espectar
- <img src="../../docs/art/icons/event-entities.svg" width="20" height="20" alt=""> Checagens de entidades: limites de spawn, explosões, fogo, modelos proibidos, arma não possuída
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Alertas por webhook do Discord (português por padrão)
- <img src="../../docs/art/icons/event-txadmin.svg" width="20" height="20" alt=""> Espelhamento de bans e avisos do txAdmin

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
- Substitui a integração fivem básica do repositório principal. Não rode as duas no mesmo servidor.
- Eventos de outros resources são monitorados, não bloqueados: os handlers deles ainda rodam se não checarem cancelamento.
- O txAdmin não tem API pública de ban para resources: bans e avisos dele vão para o Discord, e bans daqui usam a lista própria do pacote.
- vRP e vRPex não têm evento estável para mudança de dinheiro: saldos são consultados e comparados com os eventos ligados.
- O servidor não informa contato com o chão, então a detecção de noclip por flutuação fica desligada.
- Vereditos só são registrados até ligar enforce (padrão desligado).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Sintaxe ou compilação verificada localmente
