<p align="center"><img src="../../docs/art/headers/palworld.svg" alt="Palworld" width="100%"></p>

# Valkyr: Palworld

[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

Usa a API REST oficial do servidor dedicado: posições, ping e níveis uma vez por segundo, com kick e ban pela mesma API. Nenhum arquivo do jogo é alterado.

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> Método: poller using the official REST API (no mod)  
<img src="../../docs/art/icons/cat-survival.svg" width="20" height="20" alt=""> Categoria: Jogos de sobrevivência  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Testes passam localmente**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Como funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `survival/palworld`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can reach the REST port (keep it private)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `palworld.example.json copied to palworld.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).
- Palworld dedicated server with RESTAPIEnabled=True and an AdminPassword
- Python 3.8 ou superior

## Instalação

1. Obtenha a pasta `survival/palworld` deste repositório (ou compile: `python -m unittest discover -s tests`).
2. Instale `survival/palworld` em `any machine that can reach the REST port (keep it private)` no servidor.
3. Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `palworld.example.json copied to palworld.json`.
4. Edite `palworld.example.json copied to palworld.json`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.
5. Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.

## Configuração

`palworld.example.json copied to palworld.json`

| Opção | Padrão | Significado |
|---|---|---|
| `palworld.host / port` | `127.0.0.1 / 8212` | A API REST do servidor dedicado (RESTAPIPort em PalWorldSettings.ini). Mantenha fora da internet pública. |
| `palworld.admin_password` | `(required)` | O AdminPassword do servidor (HTTP basic auth, usuário admin). |
| `poll_seconds` | `1` | Segundos entre consultas da lista de jogadores. |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban. |

## Eventos enviados ao Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada e saída com id de conta estável
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimento com taxa limitada
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economia e inventário
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping e perda de pacotes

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

- Somente no servidor: nada é instalado nem lido nas máquinas dos jogadores.
- O servidor não expõe mira nem tiros aqui: apenas movimento, entradas e economia.
- A plataforma não informa tiros ao servidor aqui, então detectores de aimbot ficam sem dados.
- Vereditos só são registrados até ligar enforce (padrão desligado).
- Confira os termos de serviço atuais do jogo sobre mods em servidores antes de usar.

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Testes passam localmente
