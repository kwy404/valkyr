---
title: FAQ
description: Respostas curtas sobre o valkyr: drivers de kernel, falsos positivos, custo, jogos suportados, Cheat Engine, armazenamento, roleplay e como ajudar.
---

## O valkyr é um anti-cheat de kernel?

Não por padrão. A camada de servidor toma todas as decisões e roda em modo usuário. O scanner de cliente roda dentro do processo do jogo sem privilégios de administrador. O sensor de kernel (um driver KMDF no Windows que cada estúdio assina, eBPF no Linux) vem desligado por padrão, só roda depois que o jogador ativa pelo app da bandeja e só acrescenta indícios que o servidor pondera. Veja [camadas de proteção](doc:protection-tiers).

## Um anti-cheat no servidor consegue mesmo pegar aimbots?

Os descarados na hora, os humanizados ao longo de muitos confrontos. A [avaliação](home:#eval) mostra as taxas por tipo de cheat na simulação, inclusive os que ele deixa passar. Veja o [modelo de ML](doc:ml-model) e o [modelo de ameaças](doc:threat-model).

## Ele vai banir meus melhores jogadores?

Ele foi projetado para não fazer isso. Ações de punição exigem evidências de duas regras ou grupos independentes, sinais de mira correlacionados contam como um só, a evidência decai e banimentos permanentes ficam desligados a menos que você os ative. Comece no modo só de registro e observe os vereditos primeiro.

## Ele pega Cheat Engine e DLLs injetadas?

Com a camada opcional valkyr-guard, ele reporta ferramentas conhecidas, handles de memória estranhos, edições de código, threads remotas e módulos mapeados manualmente como achados assinados. Eles são indícios: o servidor ainda precisa das próprias evidências antes de agir.

## Quais jogos ele suporta?

Qualquer jogo cujo servidor você controla: por uma bridge para um jogo existente, pelo SDK da sua engine ou por HTTP simples. Veja a seção Jogos na barra lateral e [Seu próprio jogo](doc:your-own-game).

## Funciona com servidores de roleplay de GTA V?

Sim, por meio de resources no lado do servidor para FiveM, RedM, alt:V e RAGE:MP. O resource de roleplay para FiveM tem adaptadores para ESX, QBCore, Qbox, ox_core e vRP, um firewall de eventos com honeypots e checagens de economia.

## Onde os dados ficam armazenados?

Nas suas máquinas: um único arquivo SQLite por padrão, ou um banco PostgreSQL compartilhado para uma rede de servidores. Veja [Configuração](doc:configuration#storage).

## Quanto custa?

Nada. O valkyr é open source sob MIT ou Apache 2.0, você mesmo hospeda e não existe plano pago.

## Posso usar junto com outro anti-cheat?

Sim. O valkyr só lê a telemetria do servidor, então não entra em conflito com um anti-cheat no lado do cliente. Muitos jogos deveriam combinar os dois.

## Como reporto um bug ou um bypass?

Abra uma issue no [GitHub](https://github.com/kwy404/valkyr/issues). Para um bypass que prejudicaria servidores hoje, peça primeiro um canal privado na issue em vez de publicar os detalhes.
