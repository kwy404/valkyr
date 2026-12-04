---
title: Camadas de proteção
description: As três camadas do valkyr: a camada de servidor que decide, o scanner de cliente dentro do jogo e o sensor de kernel opcional que o jogador ativa.
---

O valkyr protege um jogo em até três camadas. O operador do servidor escolhe, por jogo, quais camadas são esperadas. O jogador escolhe se a camada de kernel pode rodar na máquina dele.

| Camada | Onde roda | Padrão | Decide alguma coisa? |
| --- | --- | --- | --- |
| 1, servidor | ao lado do seu servidor de jogo | sempre ativa | sim, é a única camada que decide |
| 2, scanner de cliente | dentro do processo do jogo, modo usuário | ativa quando o jogo inclui o cliente | não, reporta achados assinados |
| 3, sensor de kernel | kernel do sistema operacional | desligada, o jogador ativa | não, reporta lotes assinados |

Todo sinal de cliente e de kernel tem um limite de severidade (no máximo 0.6), então evidências do cliente sozinhas nunca chegam à faixa em que uma política age. O servidor precisa primeiro das próprias evidências. Veja [conceitos](doc:concepts) para entender como severidade, confiança e política se encaixam.

## Camada 1: o servidor

O `valkyr-core` e o `valkyr-server` leem o que o seu servidor de jogo já sabe: movimento, tiros, mira, timing e economia. Eles geram flags com um id de regra, uma severidade e os números por trás, mantêm o registro de confiança, abrem casos de revisão e verificam tudo o que as outras duas camadas enviam. A camada 1 nunca é opcional. Veja [detectores](doc:detectors) e o [modelo de ML](doc:ml-model).

## Camada 2: o scanner de cliente

O `valkyr-client` fornece heartbeats assinados e um manifesto de integridade do jogo. O `valkyr-scan` adiciona detecção em tempo real dentro do processo do jogo. Ele nunca bane, nunca dá kick e nunca bloqueia: ele envia achados tipados e assinados, e o servidor os pondera.

| Varredura | Intervalo | O que ela observa |
| --- | --- | --- |
| baseline | uma vez no início | mapa de módulos, hashes das seções, tabelas de importação e exportação, prólogos das exportações monitoradas |
| rápida | a cada 5 s | módulos novos, threads estranhas, prólogos, registradores de debug, exceções, debugger |
| profunda | a cada 30 s com 40 por cento de variação | hashes das seções em blocos, memória executável sem arquivo por trás, padrões do pacote, processos, handles, janelas, drivers |

O que isso pega na prática:

- **Cheat Engine e ferramentas parecidas**: um processo ou janela de ferramenta conhecida do pacote assinado, ou outro processo com um handle de memória para o jogo.
- **Edições de memória**: seções de código ou de dados somente leitura alteradas, encontradas pelos hashes em blocos. A variação no timing e a ordem embaralhada dos blocos dificultam restaurar os bytes logo antes de uma checagem.
- **Injeção**: módulos sem assinatura ou em lugares estranhos, imagens PE na memória sem arquivo, threads que começam em LoadLibrary ou fora de qualquer módulo, inline hooks e tabelas de importação ou exportação alteradas.
- **Debuggers e tracers**: um debugger conectado, breakpoints de hardware, exceções inesperadas, ptrace no Linux.

Nomes locais (caminhos de módulos, nomes de processos, classes de janela) nunca saem da máquina em texto puro. Um achado leva um id de entrada do pacote, como `cheat_engine`, ou um hash com salt por sessão. Veja [privacidade](doc:privacy).

## Camada 3: o sensor de kernel

Desligado por padrão. O jogador ativa a partir de uma tela de consentimento no app da bandeja que diz exatamente o que ele faz, e remove com um clique. Ele só fica armado enquanto um jogo protegido está rodando.

| Plataforma | Mecanismo | O que faz |
| --- | --- | --- |
| Windows | driver KMDF, início sob demanda | remove os direitos de leitura, escrita e thread dos handles que outros processos abrem para o jogo, reporta threads remotas e carregamento de drivers |
| Linux | eBPF LSM e tracepoints | nega ptrace attach e acesso à memória entre processos para o jogo, reporta as tentativas |
| macOS | extensão Endpoint Security | por enquanto, só o design |

O driver do Windows nunca faz hook nem altera nada, nunca se esconde, nunca lê arquivos nem a memória do jogo e nunca usa a rede. Cada estúdio assina e distribui o próprio driver; o projeto publica apenas o código e builds não assinados.

## A política do jogo

```toml
[[game]]
id = "arena"
name = "Arena"
minimum_tier = 2          # 1 or 2
kernel = "optional"       # "off", "optional" or "required"
kernel_bonus = true       # optional only: lower suspicion floor with tier 3
```

- `kernel = "off"`: o sensor nunca é armado para este jogo.
- `kernel = "optional"`: os jogadores podem ativar; ninguém é recusado sem ele.
- `kernel = "required"`: só jogadores com o sensor armado são aceitos. Se você exigir isso nas ranqueadas, mantenha uma fila casual em que ele seja opcional.

Uma camada ausente nunca bane ninguém. No máximo, ela permite que um servidor se recuse a iniciar uma partida quando o operador exige aquela camada.

## O que nenhuma camada impede

Cheats de hardware (placas DMA, dispositivos externos de mira) e cheats de hypervisor ficam abaixo de tudo o que o cliente ou o kernel conseguem ver. O servidor ainda enxerga o efeito deles na mira e na informação ao longo de muitos confrontos. O [modelo de ameaças](doc:threat-model) lista esses casos com honestidade.
