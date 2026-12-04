[English](README.md) | **Português** | [Español](README.es.md) | [日本語](README.ja.md)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
    <img src="assets/banner-light.svg" alt="valkyr: anti-cheat aberto para todo jogo. Servidor primeiro; camadas de cliente e kernel são opcionais." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/kwy404/valkyr/actions/workflows/ci.yml"><img src="https://github.com/kwy404/valkyr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/valkyr-core"><img src="https://img.shields.io/crates/v/valkyr-core.svg" alt="crates.io valkyr-core"></a>
  <a href="https://docs.rs/valkyr-core"><img src="https://img.shields.io/docsrs/valkyr-core" alt="docs.rs"></a>
  <a href="#licença"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="Licença: MIT OR Apache-2.0"></a>
  <img src="https://img.shields.io/badge/MSRV-1.87-orange.svg" alt="MSRV 1.87">
</p>

**O valkyr é um anti-cheat open source para jogos multiplayer, escrito em Rust.** Ele faz detecção de cheats no lado do servidor: o seu servidor de jogo envia o que já acontece em uma partida (movimento, tiros, habilidades, economia, itens) e o valkyr responde com vereditos explicáveis, construídos a partir de checagens de física, perícia de mira, um pequeno modelo de mira com machine learning e um trust score bayesiano. Ele roda só em modo usuário, sem driver de kernel, sem componente de boot e sem privilégios de administrador, e funciona com qualquer engine por meio de uma biblioteca Rust, uma C ABI ou uma API HTTP.

Site e documentação: https://kwy404.github.io/valkyr/

> Status: a versão 0.1.0 ainda não foi marcada. Tudo neste README descreve o código na `main`. Os links de download apontam para os assets que o fluxo de release publica assim que a primeira tag existir; até lá, compile a partir do código (veja o [Início rápido](#início-rápido)).

## Conteúdo

- [Por que valkyr](#por-que-valkyr)
- [Princípios](#princípios)
- [Camadas de proteção](#camadas-de-proteção)
- [Início rápido](#início-rápido)
- [Biblioteca Rust](#biblioteca-rust)
- [Engines e integrações](#engines-e-integrações)
- [Arquitetura](#arquitetura)
- [Detectores](#detectores)
- [Modelo de mira com machine learning](#modelo-de-mira-com-machine-learning)
- [Avaliação](#avaliação)
- [Comparação por categoria](#comparação-por-categoria)
- [Quando o valkyr não basta](#quando-o-valkyr-não-basta)
- [Caminho de adoção](#caminho-de-adoção)
- [Banimentos, recursos e revisão da comunidade](#banimentos-recursos-e-revisão-da-comunidade)
- [API do servidor e webhooks](#api-do-servidor-e-webhooks)
- [SDK de cliente e privacidade](#sdk-de-cliente-e-privacidade)
- [Instaladores e pacotes](#instaladores-e-pacotes)
- [Benchmarks](#benchmarks)
- [Compatibilidade](#compatibilidade)
- [Estrutura do workspace](#estrutura-do-workspace)
- [FAQ](#faq)
- [Site](#site)
- [Licença](#licença)

## Por que valkyr

Muitos sistemas anti-cheat são fechados, licenciados por título, presos a uma plataforma, ou pedem que os jogadores instalem um driver de kernel que eles não conseguem inspecionar, e muitas comunidades que mantêm os próprios servidores simplesmente não conseguem usá-los. O valkyr é para:

- **Estúdios indie** que lançam um jogo multiplayer sem orçamento para um anti-cheat comercial.
- **Servidores privados e de comunidade** (sobrevivência, sandbox, shooters) cujos operadores controlam o servidor, mas não o cliente.
- **Comunidades de roleplay** que precisam mais de checagens de economia, itens e teleporte do que de checagens de mira.
- **Ligas e torneios** que querem evidências que possam mostrar aos jogadores e aos árbitros.
- **Estúdios maiores** que querem uma camada auditável no lado do servidor ao lado do anti-cheat de cliente que já usam.

O que ele resolve:

- Detecta os cheats que deixam rastros no que o servidor já sabe: speed hacks, fly, teleporte, noclip, scripts de bunny hop, rapid fire, aimbots descarados e parcialmente humanizados, triggerbots, silent aim, acertos através de paredes, pacotes reenviados, manipulação de relógio, itens duplicados e mudanças impossíveis na economia.
- Explica cada flag com a regra, o valor medido e o limite, para que um moderador possa conferir e um jogador possa recorrer.
- Nunca confia no cliente. O servidor de jogo continua sendo a autoridade, e os sinais do lado do cliente só acrescentam peso.
- Dá ao servidor ferramentas para enviar menos: visibility culling, culling de som, embaralhamento de posição e iscas honeypot, para que um wallhack tenha menos para mostrar.

## Princípios

- **Só modo usuário.** O próprio valkyr nunca instala um driver de kernel, nunca precisa de privilégios de administrador, não tem componente de boot e nunca varre arquivos, processos ou dados pessoais do jogador que não tenham a ver com o jogo. A camada de kernel opcional fica em um projeto separado e é opt in para o jogador (veja [Camadas de proteção](#camadas-de-proteção)).
- **Privacidade em primeiro lugar.** Tudo o que o SDK de cliente opcional envia está listado campo por campo no [PRIVACY.md](PRIVACY.md): chaves aleatórias por sessão, hashes do build e dos arquivos do próprio jogo e alguns poucos estados de adulteração do tipo sim ou não. Nenhum identificador de hardware, nenhum nome de usuário, nenhuma lista de processos, nenhuma captura de tela.
- **Modelo de ameaças honesto.** Qualquer coisa na máquina do jogador pode ser contornada pelo dono dela. O servidor é a autoridade; os sinais do cliente são indícios que aumentam um pouco a suspeita e nunca decidem sozinhos. O [THREAT-MODEL.md](THREAT-MODEL.md) diz o que o valkyr impede e o que nenhum sistema impede.
- **Independente de engine.** Os eventos são JSON simples ou structs Rust em metros e graus. Unity, Unreal, Godot, Bevy ou uma engine própria falam todas a mesma API.
- **Vereditos explicáveis.** Toda flag informa a sua regra, os valores observados e os limites; todo veredito lista quanto cada regra contribuiu para a probabilidade posterior.
- **Limiares configuráveis.** Todo limite e todo peso de regra é um campo em `valkyr.toml` ou em `valkyr_core::Config`.
- **Sem banimentos permanentes automáticos por padrão.** A política não tem limiar de `ban` a menos que você defina um, kick e ações mais fortes exigem evidências de pelo menos duas regras independentes, a evidência decai com meia vida de 30 minutos, e os banimentos automáticos do servidor são temporários a menos que você configure de outro jeito.

## Camadas de proteção

| Camada | Onde roda | Obrigatória | O que é |
|---|---|---|---|
| Servidor | O seu servidor de jogo e o serviço valkyr | Sim, esta é a defesa | Detectores, registro de confiança e política do `valkyr-core`; API HTTP, moderação, júri de revisão e webhooks do `valkyr-server`; auxiliares de culling e de iscas. |
| Cliente | Dentro do processo do jogo, modo usuário | Opcional | `valkyr-client`: heartbeats assinados, manifesto de integridade dos arquivos do próprio jogo, valores protegidos e alguns sinais de adulteração. Aumenta o custo dos cheats casuais e acrescenta indícios de baixo peso. |
| Kernel | Sistema operacional do jogador | Opcional, o jogador ativa | Não faz parte deste repositório. Só por meio do componente separado [valkyr-guard](#valkyr-guard) (ou de um anti-cheat de cliente de terceiros que você já distribui). O valkyr nunca exige um driver. |

A camada de servidor funciona sozinha. A ausência da camada de cliente ou de kernel nunca bane ninguém.

<a id="valkyr-guard"></a>
O **valkyr-guard** é um projeto separado com as camadas do lado do cliente e do kernel: um scanner em tempo real em modo usuário (`valkyr-scan`), um agente local, um app complementar na bandeja com tela de consentimento em quatro idiomas e sensores de kernel opcionais (um driver KMDF para Windows, um sensor eBPF para Linux e um design para o Endpoint Security do macOS). O sensor de kernel vem desligado por padrão; o jogador ativa pelo app complementar, pode remover com um clique, e ele só roda enquanto um jogo protegido está rodando. Os achados chegam ao valkyr-server como envelopes assinados com Ed25519 em `POST /v1/guard/signals` e viram indícios `client.guard.*`; um veredito construído só com evidências do cliente fica em `review`, a menos que o operador liste um tipo de sinal como forte. O valkyr-guard publica apenas o código e builds não assinados: um estúdio que quer a camada de kernel assina e distribui o próprio driver.

## Início rápido

1. **Baixe** o servidor para a sua plataforma em [Releases](https://github.com/kwy404/valkyr/releases/latest). Todo asset mantém o mesmo nome entre versões:

   | Plataforma | App de instalação | Pacote | Arquivo compactado |
   |---|---|---|---|
   | Windows x64 | `valkyr-setup-windows-x64.exe` | `valkyr-windows-x64.msi` | `valkyr-x86_64-pc-windows-msvc.zip` |
   | Windows arm64 | `valkyr-setup-windows-arm64.exe` | `valkyr-windows-arm64.msi` | `valkyr-aarch64-pc-windows-msvc.zip` |
   | macOS Apple silicon | `valkyr-setup-macos-arm64.zip` | `valkyr-macos-arm64.pkg`, `valkyr-macos-arm64.dmg` | `valkyr-aarch64-apple-darwin.tar.gz` |
   | macOS Intel | `valkyr-setup-macos-x64.zip` | `valkyr-macos-x64.pkg`, `valkyr-macos-x64.dmg` | `valkyr-x86_64-apple-darwin.tar.gz` |
   | Linux x64 | `valkyr-setup-linux-x64` | `valkyr-linux-x64.deb`, `.rpm`, `.AppImage` | `valkyr-x86_64-unknown-linux-gnu.tar.gz` |
   | Linux arm64 | `valkyr-setup-linux-arm64` | `valkyr-linux-arm64.deb`, `.rpm`, `.AppImage` | `valkyr-aarch64-unknown-linux-gnu.tar.gz` |
   | Docker | | `ghcr.io/kwy404/valkyr-server` | |

   ```sh
   curl -LO https://github.com/kwy404/valkyr/releases/latest/download/valkyr-x86_64-unknown-linux-gnu.tar.gz
   tar xzf valkyr-x86_64-unknown-linux-gnu.tar.gz && cd valkyr-*-x86_64-unknown-linux-gnu
   ```

   Ou compile a partir do código com Rust 1.87 ou mais recente: `cargo build --release -p valkyr-server --bins` (binários `valkyr` e `valkyr-server` em `target/release`).

2. **Gere uma config e suba o servidor.**

   ```sh
   valkyr init     # writes valkyr.toml with five fresh random keys (ingest, read, review, moderator, admin)
   valkyr run      # listens on 127.0.0.1:7420
   ```

3. **Envie eventos.** O seu servidor de jogo envia telemetria com a chave `ingest` do `valkyr.toml` (a chave da entrada `game-server`). Este lote move o jogador 7 um metro a cada 50 ms, 20 m/s contra um limite de 7 m/s:

   ```sh
   INGEST_KEY=vk_...   # from valkyr.toml
   python3 -c 'import json; print(json.dumps({"events": [{"type": "frame", "player": 7, "seq": i + 1, "client_time_ms": i * 50, "server_time_ms": i * 50 + 30, "position": {"x": i, "y": 0, "z": 0}, "yaw": 0, "pitch": 0, "on_ground": True, "jump": False} for i in range(200)]}))' > batch.json
   curl -s -X POST http://127.0.0.1:7420/v1/matches/m1/events \
     -H "Authorization: Bearer $INGEST_KEY" -H "Content-Type: application/json" \
     --data-binary @batch.json
   ```

4. **Veja o veredito.** A resposta traz todos os vereditos do lote. Cada um se explica (versão resumida):

   ```json
   {"accepted":200,"verdicts":[{"player":7,"flags":[{"rule":"movement.speed","category":"movement",
     "summary":"averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance",
     "evidence":[{"name":"speed","observed":20.0,"limit":7.7,"unit":"m/s"}]}],
     "probability":0.712,"action":"review","reason":"review: probability 0.712 from 1 rule(s) (movement.speed)"}]}
   ```

   Uma regra sozinha chega no máximo a `review`: kick e ações mais fortes exigem uma segunda regra independente. Consulte o jogador depois com a chave `read`: `curl -H "Authorization: Bearer $READ_KEY" http://127.0.0.1:7420/v1/players/7/trust`.

5. **Adicione um webhook.** No `valkyr.toml`, descomente o bloco `[[webhooks]]` que o `valkyr init` gerou (ele já traz um segredo aleatório), aponte a `url` para o seu receptor e reinicie. Toda entrega é assinada; veja [API do servidor e webhooks](#api-do-servidor-e-webhooks) para o código de verificação.

Os mesmos passos estão no site: [Início rápido](https://kwy404.github.io/valkyr/docs/quick-start.html). Com Docker: `docker run -p 7420:7420 -v ./valkyr.toml:/etc/valkyr/valkyr.toml ghcr.io/kwy404/valkyr-server` com `bind = "0.0.0.0:7420"` e `state_dir = "/var/lib/valkyr"` no arquivo montado.

## Biblioteca Rust

Um servidor de jogo em Rust pode embutir o engine diretamente, sem nenhum serviço no meio:

```sh
cargo add valkyr-core
```

```rust
use valkyr_core::{Action, Config, Engine, Event, Frame, Vec3};

fn main() {
    // Defaults are tuned for a shooter; every threshold is a public field.
    let mut config = Config::default();
    config.movement.max_speed = 7.0; // meters per second
    config.trust.policy.kick = Some(0.97); // posterior probability
    let mut engine = Engine::new(config);

    // Player 7 covers 1 m every 50 ms: 20 m/s against a 7 m/s limit.
    for i in 0..200u64 {
        let frame = Frame {
            player: 7,
            seq: i + 1,
            client_time_ms: i * 50,
            server_time_ms: i * 50 + 30,
            position: Vec3::new(i as f64, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            jump: false,
        };
        for verdict in engine.ingest(&Event::Frame(frame)) {
            for flag in &verdict.flags {
                println!("{}: {}", flag.rule, flag.summary);
            }
            println!("  -> {:?} ({})", verdict.action, verdict.reason);
        }
    }

    let report = engine.trust(7, 10_000);
    println!("trust {:.1} / 100, action {:?}", report.trust, report.action);
    // One rule alone never enforces: kick and above need two distinct rules.
    assert!(matches!(report.action, Action::Log | Action::Review | Action::ShadowQueue));

    // Everything a reviewer needs, as JSON.
    let bundle = engine.evidence(7, 10_000, None);
    println!("{} flags in the evidence bundle", bundle.flags.len());
}
```

Saída (a evidência de uma regra satura em três vezes o seu peso, então a probabilidade para em 0.713):

```text
movement.speed: averaged 20.00 m/s over 500 ms, limit 7.70 m/s with tolerance
  -> None (no action: probability 0.092 from 1 rule(s) (movement.speed))
movement.speed: averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance
  -> Log (log: probability 0.333 from 1 rule(s) (movement.speed))
movement.speed: averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance
  -> Review (review: probability 0.712 from 1 rule(s) (movement.speed))
...
trust 28.8 / 100, action Review
5 flags in the evidence bundle
```

Outros pontos de entrada: `Engine::set_world` (colisores e oclusores do mapa para a linha de visão), `Engine::detect` (flags brutas sem o registro de confiança), `Engine::judge`, `Engine::match_reports`, `Engine::start_recording` e `Recording::replay` (o engine não lê relógio nem fonte aleatória, então uma gravação reproduz os mesmos vereditos), `valkyr_core::visibility` (culling, audibilidade, embaralhamento de posição, posicionamento de iscas) e `valkyr_core::review::ReviewBoard` (júri). Veja [o guia do SDK de Rust](https://kwy404.github.io/valkyr/docs/sdk-rust.html) e a documentação da crate.

## Engines e integrações

| Engine ou linguagem | Como | Status | Guia |
|---|---|---|---|
| Rust (Bevy, engine própria) | `valkyr-core` no mesmo processo | testado | [sdk-rust](https://kwy404.github.io/valkyr/docs/sdk-rust.html) |
| C, qualquer engine com C ABI | `valkyr-ffi` (`cdylib` e `staticlib`) e [`valkyr.h`](crates/valkyr-ffi/include/valkyr.h) | compilado e executado com MSVC por `cargo test -p valkyr-ffi` | [bindings/c](bindings/c/README.md), [sdk-c](https://kwy404.github.io/valkyr/docs/sdk-c.html) |
| C++ e Unreal Engine | wrapper RAII C++17 header only `valkyr.hpp`, sem exceções | compilado e executado com MSVC; notas da Unreal não compiladas dentro de um projeto Unreal | [bindings/cpp](bindings/cpp/README.md), [sdk-cpp](https://kwy404.github.io/valkyr/docs/sdk-cpp.html) |
| C#, Unity e .NET | wrapper P/Invoke em um único arquivo `Valkyr.cs` | compilado e com smoke test no .NET Framework 4.8.1; exemplo de Unity não testado | [bindings/csharp](bindings/csharp/README.md), [sdk-csharp](https://kwy404.github.io/valkyr/docs/sdk-csharp.html) |
| Godot 4 | bridge em GDScript para o valkyr-server via HTTP no servidor dedicado | exemplo não testado | [bindings/godot](bindings/godot/README.md), [sdk-godot](https://kwy404.github.io/valkyr/docs/sdk-godot.html) |
| Qualquer coisa que fale HTTP | API JSON do valkyr-server | descrição do protocolo e exemplos com curl | [integrations/http-bridge](integrations/http-bridge/README.md) |

Comece por [Seu próprio jogo](https://kwy404.github.io/valkyr/docs/your-own-game.html) se é você quem escreve o servidor do jogo.

### Integrações com jogos

Bridges no lado do servidor para jogos existentes, em [`integrations/`](integrations/README.md). Cada uma roda só no servidor de jogo do próprio operador; nenhuma roda na máquina dos jogadores, lê a memória do cliente do jogo ou interage com o anti-cheat do próprio jogo.

| | Jogo | Bridge | Status | Guia |
|---|---|---|---|---|
| Shooter | Counter-Strike 2 | plugin CounterStrikeSharp (C#, .NET 8) | exemplo não testado, conversão de unidades compilada e testada | [guia](https://kwy404.github.io/valkyr/docs/games/cs2-counterstrikesharp.html), [código](integrations/cs2-counterstrikesharp/README.md) |
| Sandbox | Minecraft (Paper) | plugin Paper (Java 21) | exemplo não testado | [guia](https://kwy404.github.io/valkyr/docs/games/minecraft-paper.html), [código](integrations/minecraft-paper/README.md) |
| Sobrevivência | Rust (Oxide/uMod) | plugin Oxide (C#) | exemplo não testado | [guia](https://kwy404.github.io/valkyr/docs/games/rust-oxide.html), [código](integrations/rust-oxide/README.md) |
| Sandbox | Garry's Mod | addon Lua no lado do servidor | exemplo não testado | [guia](https://kwy404.github.io/valkyr/docs/games/garrysmod.html), [código](integrations/garrysmod/README.md) |
| Roleplay | GTA V (FiveM) | resource de servidor (Lua) | exemplo não testado | [guia](https://kwy404.github.io/valkyr/docs/games/fivem.html), [código](integrations/fivem/README.md) |
| MOBA | Custom games de Dota 2 | VScript de custom game (Lua), só custom games | exemplo não testado | [guia](https://kwy404.github.io/valkyr/docs/games/dota2-custom-games.html), [código](integrations/dota2-custom-games/README.md) |
| Qualquer | Qualquer jogo com HTTP | HTTP e JSON simples | descrição do protocolo | [guia](https://kwy404.github.io/valkyr/docs/games/http-bridge.html), [código](integrations/http-bridge/README.md) |

"Exemplo não testado" significa que o código segue a API documentada da plataforma, mas ainda não foi executado contra o servidor de jogo real; cada README lista o que verificar.

Um catálogo maior fica no projeto separado [valkyr-integrations](https://github.com/kwy404/valkyr-integrations): 48 entradas entre engines de jogos (Unity, Godot, Unreal, Bevy, Roblox), SDKs (Node.js, Python, Go, Java, .NET), servidores Source e GoldSrc, servidores e proxies de Minecraft Java e Bedrock, jogos de sobrevivência, frameworks de roleplay e webhooks de partidas de ligas, cada uma com passos de instalação em quatro idiomas e uma etiqueta de status (testes passando, compilação verificada, não testado em um servidor real, ou só documentação).

## Arquitetura

```text
 game server (authority)              valkyr (library in process, or valkyr-server over HTTP)
+---------------------------+  events  +-----------------------------------------------------------+
| simulation, hit checks    |--------->| detectors: movement, view, combat, aim, info, network,    |
| + bridge, SDK or library  |          | economy, state, aim.model, aim.seq, stats, accounts       |
+---------------------------+          |      | flags (rule, measured values, limits)              |
     ^          |                      |      v                                                    |
     |          | culled state:        | trust ledger: Bayesian log odds, decay, groups, caps      |
     |          | only what each       |      | verdicts (probability, action, explanation)        |
     |          | client may see/hear  |      v                                                    |
     |          v                      | policy: log, review, shadow_queue, kick, restrict         |
     |    game clients                 +------+----------------------------------------------------+
     |    + valkyr-client (optional):         |
     |      signed heartbeats, relayed by     +--> action queue (GET /v1/actions), signed webhooks,
     |      the game server as client hints   |    bans and appeals, review jury, audit log,
     |    + valkyr-guard (separate, opt in):  |    SSE stream, Prometheus metrics
     |      signed guard signals as hints     |
     +----------------------------------------+  actions back to the game server
```

## Detectores

Toda flag carrega um id de regra. Os padrões abaixo vêm de `valkyr_core::Config::default()`; o peso é a razão de log verossimilhança padrão em `trust.rule_llr`. Todos podem ser alterados por jogo.

| Regra | O que mede | Principais padrões | Peso |
|---|---|---|---:|
| `movement.speed` | velocidade horizontal média em uma janela, com margem para latência | `max_speed` 7.0 m/s, `speed_tolerance` 0.1, janela de 500 a 1000 ms | 1.6 |
| `movement.teleport` | salto de posição sem um spawn autorizado pelo servidor | `teleport_distance` 10 m | 2.0 |
| `movement.fly` | no ar por mais tempo do que a gravidade permite | `gravity` 20 m/s2, `hover_limit_ms` 450 | 2.2 |
| `movement.jump` | pulo mais alto do que o possível | `max_jump_height` 1.3 m, `height_tolerance` 0.25 | 1.5 |
| `movement.noclip` | trajeto através de colisores declarados | `collider_skin` 0.05 m | 2.2 |
| `movement.ground_spoof` | afirma estar apoiado no nada | `ground_spoof_frames` 20 | 0.8 |
| `movement.bhop` | pulos consecutivos com timing perfeito | `bhop_min_hops` 8, `bhop_perfect_ratio` 0.9 | 1.6 |
| `movement.invalid` | valores não finitos ou malformados | | 2.0 |
| `view.pitch`, `view.spin` | pitch fora da faixa, rotação de spin bot | `max_pitch` 90 graus, `spin_degrees` 1800 em 600 ms | 3.0, 2.5 |
| `combat.fire_rate`, `combat.cooldown` | tiros ou habilidades mais rápidos do que a tabela de armas | arma 0: 100 ms, tolerância de 8 ms, 3 violações; tolerância de cooldown de 50 ms | 2.2, 2.0 |
| `combat.hit_invalid`, `combat.range`, `combat.through_wall` | acertos informados fora da hitbox rebobinada, além do alcance ou através de paredes | rebobina até 400 ms, alcance de 150 m, 3 acertos inválidos | 1.2, 1.5, 1.2 |
| `combat.silent_aim` | acerto em um alvo longe de onde o jogador olhava | `silent_aim_deg` 8 | 1.8 |
| `aim.snap` | grandes snaps da visão logo antes de um tiro | pelo menos 12 graus em no máximo 40 ms, 3 em 60 s | 2.0 |
| `aim.trigger` | atira assim que a mira chega a um alvo | atraso mediano abaixo de 45 ms em pelo menos 8 amostras | 2.5 |
| `aim.reaction` | tempos de reação desumanos | mediana abaixo de 120 ms em pelo menos 8 amostras | 2.0 |
| `aim.model` | modelo logístico sobre 14 features de mira por partida | probabilidade 0.97 depois de 12 aquisições de alvo | 2.5 |
| `aim.seq` | modelo de sequência sobre o movimento de visão tick a tick (veja abaixo) | agregado de 1.77 log odds depois de 10 janelas | 2.0 |
| `stats.outlier`, `aim.outlier` | muito longe da faixa de habilidade do jogador | z score 3.0, faixas de 250 de rating, 40 amostras | 1.2 |
| `info.wallhack` | acompanhar e pré-mirar inimigos que o jogador não consegue ver | pontuação 0.75 em pelo menos 600 frames ocultos e 6 aparições | 2.6 |
| `info.decoy` | olhar para uma isca honeypot enviada só para este jogador | a menos de 2.5 graus por 8 frames, 2 episódios | 3.5 |
| `network.replay`, `network.clock_regress` | números de sequência repetidos, relógio andando para trás | janela de replay de 64 | 1.6, 0.6 |
| `network.timescale` | relógio do cliente andando rápido (speed hack) | tolerância de desvio de 4% em 8 s | 2.5 |
| `network.rate` | mais pacotes do que a taxa de tick permite | 90 Hz | 1.0 |
| `network.fake_lag` | pacotes segurados e liberados em rajadas com vantagem | 4 rajadas, razão 0.65 | 2.0 |
| `network.macro` | timing de tiro regular como o de uma máquina | entropia abaixo de 1.2 bits em 16 tiros | 1.5 |
| `economy.negative`, `.ceiling`, `.gain`, `.rate`, `.desync`, `.dupe` | invariantes de dinheiro e itens que o jogo declara | regras por recurso; checagem da cadeia de saldos | 1.5 a 2.5 |
| `state.mismatch`, `state.bounds` | o que o cliente afirma contra a verdade do servidor (munição, vida, cooldowns) | 3 divergências em 10 s, tolerância de 0.5 ou 2% | 1.4, 2.0 |
| `account.smurf`, `account.alt`, `account.linked`, `account.evasion` | checagens de conta opt in | desligadas por padrão | 0.3 a 0.7 |
| `client.problem`, `client.signal`, `client.guard.*` | indícios da camada de cliente (problemas de heartbeat, sinais de adulteração, sinais do guard) | limitados a `review` quando sozinhos | 0.3 a 1.0 |

Os sinais de mira aprendidos e correlacionados (`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier`, `aim.reaction`) formam um único grupo de evidência: o mais forte mais metade dos outros, limitado a 4.5 log odds, contado como uma fonte só. A probabilidade a priori é 0.02; a política age nas probabilidades 0.10 (log), 0.60 (review), 0.85 (shadow queue), 0.97 (kick) e 0.995 (restrict, 1440 minutos), com `ban` desligado. Lista completa com os resumos: [Detectores](https://kwy404.github.io/valkyr/docs/detectors.html); todas as opções: [Configuração](https://kwy404.github.io/valkyr/docs/configuration.html) e [`docs/config.example.toml`](docs/config.example.toml).

## Modelo de mira com machine learning

O `aim.seq` é uma pequena rede convolucional temporal 1D embutida no `valkyr-core` ([`crates/valkyr-core/models/aim-seq.json`](crates/valkyr-core/models/aim-seq.json)). Ele roda dentro do engine, sem nenhum runtime externo.

```text
match ticks (32 Hz) -> windows of 64 ticks before and 16 after each shot or target acquisition
  -> 15 channels per tick (yaw and pitch rate, speed, acceleration, off grid ratio, aim error and its rate,
     visibility, on target, time since appearance, shot, hit)
  -> conv1d 15->16 k5, conv1d 16->16 k5 d2, conv1d 16->16 k3 d2, global mean and max, dense 32->16->1 (3841 weights)
  -> Platt calibration (class balanced) so window log odds read as likelihood ratios
  -> match aggregate: mean of the calibrated window log odds, fires at 1.77 after at least 10 windows
  -> aim.seq flag, combined with rules and statistics in the aim_learned group -> trust ledger
  -> human review outcomes -> labels for the next training run (valkyr_core::learning::LabelStore)
```

Cada flag informa as janelas e os canais de entrada que mais puxaram a pontuação (atribuição por oclusão), para que um revisor veja quais confrontos pareceram errados.

Resultados em dados separados do treinador, em seeds disjuntas das de treino e validação ([`docs/data/ml-eval.json`](docs/data/ml-eval.json)):

| Medida | Valor |
|---|---:|
| AUC por janela, cheats de mira contra honestos | 0.959 |
| AUC por partida de jogador, cheats de mira contra honestos | 0.8582 |
| Partidas de jogadores honestos acima do limiar | 0 de 1408 (0 a cada 1000, limite superior de 95% em 1.92) |
| Detectado no limiar: aimbot descarado | 100% |
| Detectado no limiar: triggerbot | 77.8% |
| Detectado no limiar: aimbot humanizado | 45.8% |
| Detectado no limiar: assist de FOV baixo | 25.0% |
| Calibração (janelas): Brier score, log loss | 0.0728, 0.2384 |
| Inferência, uma thread, build release | cerca de 37.6 us por janela |

Para reproduzir (determinístico, modelo idêntico byte a byte para a mesma seed com qualquer número de threads, cerca de 35 s de trabalho em um desktop de 16 threads depois do build):

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

Detalhes do treino, opções e entrada de rótulos dos revisores: [tools/valkyr-train/README.md](tools/valkyr-train/README.md) e [Modelo de ML](https://kwy404.github.io/valkyr/docs/ml-model.html). O modelo logístico mais antigo, `aim.model` (14 features padronizadas), chega a um AUC de teste de 0.874 no simulador.

O que ele consegue ver: o formato da mira ao longo do tempo (suavização, overshoot, timing em relação ao erro da mira). O que ele não consegue ver: cheats de informação (wallhack, radar, ESP), qualquer coisa que nunca muda como o jogador mira, e assistências de mira sutis o bastante para ficar dentro da distribuição dos jogadores honestos.

## Avaliação

Todos os números vêm de `cargo run -p valkyr-sim --release -- eval` com a seed base 20261204 ([`examples/sim/RESULTS.md`](examples/sim/RESULTS.md), [`docs/data/eval.json`](docs/data/eval.json)): 300 partidas mistas (7 jogadores honestos e 3 trapaceiros em cada) e 100 partidas só com honestos, de 120 s a 32 Hz com 10 jogadores, depois de 40 partidas de aquecimento. Detecção significa que o registro de confiança chegou a `review` ou a uma ação mais forte dentro da partida; o tempo até a detecção (TTD) é medido a partir do momento em que o cheat foi ligado.

| Cheat | Partidas de jogadores | Detecção (review+) | Qualquer flag | TTD mediano |
|---|---:|---:|---:|---:|
| aimbot descarado | 57 | 100.0% | 100.0% | 19.4 s |
| aimbot humanizado | 57 | 21.1% | 45.6% | 68.4 s |
| assist de FOV baixo | 57 | 1.8% | 21.1% | 70.9 s |
| triggerbot | 57 | 66.7% | 89.5% | 51.5 s |
| wallhack | 56 | 0.0% | 5.4% | - |
| wallhack discreto | 56 | 0.0% | 3.6% | - |
| radar | 56 | 0.0% | 0.0% | - |
| ESP (com iscas) | 56 | 3.6% | 28.6% | 58.4 s |
| speedhack | 56 | 100.0% | 100.0% | 17.0 s |
| fly | 56 | 100.0% | 100.0% | 22.4 s |
| teleporte | 56 | 100.0% | 100.0% | 35.1 s |
| script de bhop | 56 | 96.4% | 100.0% | 40.4 s |
| fake lag | 56 | 5.4% | 58.9% | 72.9 s |
| frames reenviados | 56 | 100.0% | 100.0% | 20.1 s |
| cadência de tiro | 56 | 85.7% | 100.0% | 33.9 s |
| duplicação de itens | 56 | 100.0% | 100.0% | 25.3 s |

Falsos positivos em jogadores honestos (partidas mistas e só com honestos, somadas):

| Arquétipo honesto | Partidas de jogadores | Review+ a cada 1000 | Qualquer flag a cada 1000 |
|---|---:|---:|---:|
| casual | 517 | 0.0 | 21.3 |
| mediano | 517 | 0.0 | 40.6 |
| habilidoso | 517 | 0.0 | 30.9 |
| pro | 517 | 1.9 | 50.3 |
| conexão ruim | 516 | 0.0 | 52.3 |
| pula com a rodinha do mouse | 516 | 0.0 | 42.6 |
| **todos** | **3100** | **0.3** (1 de 3100) | **39.7** |

ROC por família de detectores (positivos: trapaceiros da família; negativos: todas as 3100 partidas de jogadores honestos):

- mira, agregado do modelo de sequência (o maior entre os checkpoints): AUC 0.998
- mira, probabilidade do modelo logístico de mira: AUC 0.885
- mira, evidências das regras `aim.*`: AUC 0.800
- rede, evidências das regras `network.*`: AUC 0.908
- movimento, evidências das regras `movement.*`: AUC 0.875
- informação, evidências das regras `info.*`: AUC 0.527 (razão de acompanhamento de ocultos 0.514, razão de pré-mira 0.503)

Checagem de smurf (opt in): marcou todas as 12 séries de smurf, com mediana na quinta partida, e nenhuma das 36 séries de contas novas honestas.

**O que continua difícil:**

- **Aimbot humanizado e assist de FOV baixo.** A mira deles passa pelo mesmo pipeline motor que a de uma pessoa (suavização, overshoot, mouse quantizado). O `aim.seq` leva o aimbot humanizado a cerca de uma em cinco partidas em review, mas o assist de FOV baixo quase nunca chega a review em uma única partida.
- **Wallhack, wallhack discreto e radar.** As features de informação ficam perto de AUC 0.5 nesta simulação: jogadores honestos também miram nos ângulos prováveis e em inimigos que ouviram. Esses cheats não são detectados aqui. O culling, que mantém os inimigos ocultos fora do cliente, é a defesa de verdade.
- **ESP.** Uma isca só conta quando o trapaceiro olha para ela: cerca de um jogador com ESP em cinco recebe flag por partida, e um em vinte chega a review.
- **Triggerbot perto de 100 ms** se sobrepõe aos jogadores honestos mais rápidos; com o `aim.seq`, duas em três partidas chegam a review.
- **Fake lag** parece uma conexão ruim: recebe flag em cerca de 59% das partidas, raramente review.
- **Ruído dos honestos.** Cerca de 4 em 100 partidas de jogadores honestos recebem alguma flag (principalmente coincidências com iscas e outliers de faixa); uma partida de jogador pro em 3100 chegou a review.
- **Simulação não é o mundo real.** O simulador foi escrito junto com os detectores. Trate estes números como números de regressão e uma checagem de sanidade do modelo de evidências, não como precisão em produção. Rode o valkyr no modo só de registro nos seus próprios servidores antes de agir com base nele.

## Comparação por categoria

Categorias, não produtos. "Típico" descreve o formato usual de uma categoria; produtos individuais variam.

| Critério | Anti-cheats de cliente com kernel | Sistemas de ML no servidor | Anti-cheats de cliente de ligas | Anti-cheats de servidor baseados em plugin | valkyr |
|---|---|---|---|---|---|
| Custo | tipicamente licenciado por título ou incluído em uma plataforma | tipicamente um serviço comercial | tipicamente grátis para os jogadores, pago pela liga | muitas vezes grátis ou barato | grátis, MIT OR Apache-2.0 |
| Open source, auditável | não | não | não | às vezes | sim: código, modelo, treino e avaliação |
| Dados coletados | visão ampla da máquina enquanto o jogo roda | telemetria de gameplay | visão ampla da máquina durante as partidas | eventos de gameplay de um jogo | eventos de gameplay; o SDK de cliente opcional envia só os campos do [PRIVACY.md](PRIVACY.md) |
| Driver de kernel, confiança do jogador | obrigatório, às vezes carregado no boot | nenhum | às vezes obrigatório | nenhum | nenhum; camada de kernel só pelo valkyr-guard, separado e opt in |
| Plataformas | normalmente Windows primeiro | lado do servidor, qualquer cliente | normalmente Windows | um jogo ou software de servidor | servidores Windows, macOS, Linux; qualquer cliente |
| Tempo de configuração | integração com um fornecedor | integração com um fornecedor | os jogadores instalam um cliente | instalar um plugin | lado do servidor em uma tarde, bridges e SDKs |
| Transparência sobre falsos positivos | raramente publicada | raramente publicada | raramente publicada | varia | ROC e FP a cada 1000 partidas honestas publicados e reproduzíveis |
| Modelo de mira com ML | varia | sim, fechado | raramente | raramente | sim, aberto, pode ser retreinado |
| Recursos de autoridade do servidor (culling, honeypots) | fora do escopo | às vezes | fora do escopo | às vezes | culling, culling de som, embaralhamento, iscas |
| Revisão da comunidade | não | não | às vezes por admins | não | júri embutido com checagens de precisão dos jurados e de conluio |
| Webhooks e API | específicos do fornecedor | específicos do fornecedor | limitados | varia | API HTTP documentada, webhooks assinados, stream SSE |
| Self hosting | não | normalmente não | não | sim | sim, um único binário ou container |
| Cobertura de jogos | títulos que fazem a integração | títulos que fazem a integração | jogos que a liga suporta | um jogo | qualquer jogo cujo servidor consiga enviar eventos |

## Quando o valkyr não basta

> **Leia isto antes de confiar só no valkyr.**
>
> - **Hardware DMA** lê a memória do jogo a partir de uma placa PCIe; nada na máquina enxerga isso.
> - **Cheats de hypervisor** rodam abaixo do sistema operacional.
> - **Hardware externo de mira** (dispositivos de entrada que emulam um mouse, captura de vídeo com visão computacional) produz input que parece humano para a máquina.
> - **Adulteração do cliente em jogos sem autoridade do servidor.** Se o cliente decide acertos, posições ou inventário e o servidor simplesmente acredita, nenhum anti-cheat no lado do servidor consegue separar verdade de mentira.
> - **Cheats de informação usados com disciplina** (um radar em uma segunda tela, jogando com mira honesta) quase não deixam rastro na telemetria.
>
> O valkyr só pega o que muda a forma como um jogador joga. Para elevar o nível no cliente, combine com um anti-cheat de cliente: mantenha o valkyr como a camada de autoridade e de evidências no lado do servidor, encaminhe os achados do anti-cheat de cliente como indícios `client.*` (ou por `POST /v1/guard/signals`) e deixe o registro de confiança ponderar tudo junto. Torne o servidor autoritativo primeiro e faça culling do que o cliente não deve saber: isso elimina classes inteiras de cheats em vez de detectá-las.

## Caminho de adoção

1. **Lado do servidor em uma tarde.** Rode o valkyr-server, envie frames e tiros do seu servidor de jogo ou de uma bridge, mantenha todas as ações em `log` e observe os vereditos por alguns dias.
2. **Aja sobre eles.** Ative kicks e banimentos temporários, webhooks para o seu canal de moderação, o júri de revisão e os recursos. Adicione culling e iscas onde o seu jogo permitir.
3. **Camada de cliente.** Inclua os heartbeats do `valkyr-client` no jogo: eles tornam a adulteração visível para o servidor como indícios.
4. **Camada de kernel opcional.** Só para filas competitivas, ofereça o sensor de kernel separado do valkyr-guard como opt in para o jogador, ou mantenha o anti-cheat de cliente que você já usa e envie os achados dele como indícios.

## Banimentos, recursos e revisão da comunidade

- **Ações:** `log`, `review`, `shadow_queue`, `kick`, `restrict` (temporário), `ban` (desligado a menos que configurado). Os moderadores também têm avisos e kicks (`POST /v1/warnings`, `POST /v1/kicks`).
- **Banimentos:** dos tipos `shadow` (o jogador continua jogando, pareado com outros suspeitos), `temporary` e `permanent`, com os escopos `global`, `game:<id>`, `server:<id>` e `league:<id>`. Todo banimento guarda um pacote de evidências: flags recentes, sinais do guard, ids de replay, pontuações dos modelos e o relatório de confiança.
- **Banimentos automáticos** da política de confiança são `temporary` por padrão e nunca `permanent`, a menos que você defina `[bans] auto = "permanent"`.
- **Ondas de banimento:** com `wave_mode = "interval"` ou `"delay"`, os banimentos entram em uma fila e são ativados juntos (com variação aleatória), para que os criadores de cheats não saibam qual build foi detectado.
- **Recursos:** `POST /v1/bans/{id}/appeals`, e então um moderador mantém, reverte (retira o banimento e limpa a confiança) ou reduz o banimento. Com `appeal_jury = true`, todo recurso abre um caso de revisão.
- **Júri de revisão da comunidade:** 7 jurados por caso, pelo menos 5 votos, supermaioria de 0.7, jurados ponderados pela confiança e pela precisão passada, votos ocultos, detecção de conluio (`GET /v1/review/collusion`) e uma página de revisão em `/review`. Os resultados podem virar rótulos de treino.
- **Evasão de banimento** (opt in): vínculos de conta e de dispositivo armazenados só como hashes com salt, e uma checagem na entrada em `GET /v1/players/{id}/standing`.

Mais: [Banimentos e recursos](https://kwy404.github.io/valkyr/docs/bans-appeals.html), [Revisão da comunidade](https://kwy404.github.io/valkyr/docs/community-review.html).

## API do servidor e webhooks

Chaves bearer com os papéis `ingest`, `read`, `review`, `moderator` e `admin` (admin pode fazer tudo); rate limits por chave (429 com `Retry-After`) e `Idempotency-Key` em todo POST. O contrato completo é o [`docs/openapi.json`](docs/openapi.json) (OpenAPI 3.1), os corpos dos webhooks estão descritos em [`docs/schemas`](docs/schemas), e a [referência da API](https://kwy404.github.io/valkyr/docs/api.html) é gerada a partir dele.

| Método | Caminho | Papel | Para que serve |
|---|---|---|---|
| POST | `/v1/matches/{match_id}/events` | ingest | enviar telemetria, receber vereditos |
| PUT | `/v1/matches/{match_id}/world` | ingest | declarar a geometria do mapa |
| POST | `/v1/matches/{match_id}/end` | ingest | encerrar uma partida |
| GET | `/v1/actions` | ingest | consultar a fila de punições com um cursor |
| GET | `/v1/players/{player}/trust` | read | relatório de confiança |
| GET | `/v1/players/{player}/verdicts` | read | histórico de vereditos, do mais recente ao mais antigo |
| GET | `/v1/players/{player}/evidence` | read | pacote de evidências |
| POST | `/v1/players/{player}/clear` | admin | aceitar um recurso: limpar a confiança e o histórico de vereditos |
| POST | `/v1/sessions` | ingest | abrir uma sessão de heartbeat do cliente |
| POST | `/v1/sessions/{session_id}/heartbeat` | ingest | verificar um heartbeat |
| POST | `/v1/review/jurors` | admin | adicionar ou atualizar um jurado |
| POST, GET | `/v1/review/cases` | admin, review | abrir um caso, listar os casos de um jurado |
| GET | `/v1/review/cases/{case_id}` | review | caso e evidências |
| POST | `/v1/review/cases/{case_id}/votes` | review | votar |
| POST | `/v1/review/cases/{case_id}/close` | admin | encerrar um caso |
| GET | `/v1/review/collusion` | admin | pares de jurados que votam juntos contra a maioria |
| POST, GET | `/v1/bans` | moderator | banir um jogador, listar banimentos |
| GET, DELETE | `/v1/bans/{ban_id}` | moderator | banimento com evidências, desbanir |
| POST | `/v1/bans/{ban_id}/appeals` | moderator ou ingest | abrir um recurso |
| GET | `/v1/appeals` | moderator | listar recursos |
| POST | `/v1/appeals/{appeal_id}/decision` | moderator | manter, reverter ou reduzir |
| POST | `/v1/warnings`, `/v1/kicks` | moderator | avisar ou dar kick em um jogador |
| GET | `/v1/waves` | moderator | estado das ondas de banimento |
| POST | `/v1/waves/run` | admin | rodar uma onda de banimento agora |
| POST | `/v1/links` | moderator ou ingest | registrar um token de vínculo de conta (opt in) |
| GET | `/v1/players/{player}/links` | moderator | contas vinculadas |
| GET | `/v1/players/{player}/standing` | ingest ou read | checagem na entrada: banimentos em vigor e risco de evasão |
| POST | `/v1/guard/signals` | ingest | sinais assinados do guard (indícios) |
| GET | `/v1/stream` | read | stream de Server-Sent Events ao vivo |
| GET | `/v1/audit` | admin | final do log de auditoria |
| GET | `/v1/health` | nenhum | health check |
| GET | `/metrics` | nenhum ou token de métricas | métricas do Prometheus |
| GET | `/review` | nenhum (página; as chamadas da API precisam de uma chave review) | página web do júri de revisão |

**Webhooks.** Tipos de evento: `verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`, `appeal.decided`, `guard.signal`; formato `json` ou `discord`. Cada requisição traz `Valkyr-Event`, `Valkyr-Delivery` e

```text
Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
```

Entregas que falham (erros de rede, 5xx, 429) são tentadas de novo com backoff exponencial. Só receptores `http://` são atendidos nativamente (o serviço não tem cliente TLS); coloque um relay local ou um proxy reverso TLS na frente de receptores `https://`. Verifique a assinatura sobre o corpo bruto e rejeite timestamps com mais de cinco minutos de diferença. Um receptor completo em Node.js:

```js
import { createServer } from 'node:http';
import { createHmac, timingSafeEqual } from 'node:crypto';

const SECRET = process.env.VALKYR_WEBHOOK_SECRET;

function verify(header, raw, secret, now = Date.now()) {
  let t = null;
  const sigs = [];
  for (const part of header.split(',')) {
    const [k, v] = part.split('=', 2);
    if (k === 't') t = v;
    else if (k === 'v1') sigs.push(Buffer.from(v, 'hex'));
  }
  if (t === null || Math.abs(now - Number(t)) > 5 * 60 * 1000) return false;
  const want = createHmac('sha256', secret).update(`${t}.`).update(raw).digest();
  return sigs.some((s) => s.length === want.length && timingSafeEqual(s, want));
}

createServer((req, res) => {
  const chunks = [];
  req.on('data', (c) => chunks.push(c));
  req.on('end', () => {
    const raw = Buffer.concat(chunks);
    if (!verify(req.headers['valkyr-signature'] ?? '', raw, SECRET)) {
      res.writeHead(401).end();
      return;
    }
    console.log(req.headers['valkyr-event'], raw.toString().slice(0, 160));
    res.writeHead(204).end();
  });
}).listen(9000, '127.0.0.1');
```

Em Rust, use `valkyr_server::verify_signature`; a partir de um shell, `valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F`. Mais linguagens: [Webhooks](https://kwy404.github.io/valkyr/docs/webhooks.html).

## SDK de cliente e privacidade

O `valkyr-client` é a metade opcional do lado do cliente: o jogo cria uma `ClientSession`, envia um `Hello` (chave ed25519 aleatória por sessão, hash do build, raiz do manifesto) pelo próprio servidor de jogo e responde a cada `Challenge` do servidor com um `Heartbeat` assinado. O servidor confere assinaturas, nonces, contadores, rotação de chaves, a lista de builds permitidos, a raiz do manifesto e a velocidade do relógio com o `SessionVerifier`; problemas e sinais levantados viram evidências `client` de baixo peso, nunca um veredito por si só. Ele também oferece valores `Protected<T>` e iscas `Canary` contra edição de memória.

A crate não tem código `unsafe` (as poucas chamadas ao sistema operacional ficam no `valkyr-sys` auditado, que só olha para o processo atual). Ela nunca injeta código, nunca abre nem lê outros processos, nunca instala drivers e nunca varre arquivos além dos que o jogo lista no próprio manifesto. As checagens de módulos e de overlays são opt in e enviam só hashes. A lista exata de cada campo, do que o servidor armazena e por quanto tempo está no [PRIVACY.md](PRIVACY.md). Guia: [SDK de cliente](https://kwy404.github.io/valkyr/docs/client-sdk.html); exemplo: [`crates/valkyr-client/examples/heartbeat.rs`](crates/valkyr-client/examples/heartbeat.rs).

## Instaladores e pacotes

- **App de instalação** (`valkyr-setup-*`): um instalador com a marca, em modo usuário (sem privilégios de administrador, sem drivers, sem serviços). Ele baixa só os componentes que você escolhe (servidor, CLI, SDK), verifica a assinatura ed25519 do manifesto do release com uma chave compilada no binário, confere o SHA-256 de cada arquivo e grava um recibo, para que reparar, atualizar e desinstalar mexam exatamente nesses arquivos. Disponível em inglês, português, espanhol e japonês.
- **Pacotes nativos:** MSI por usuário no Windows (`%LOCALAPPDATA%\Programs\valkyr`, com `bin` adicionado ao PATH do usuário), `.pkg` e `.dmg` no macOS, `.deb` e `.rpm` (com uma unit systemd endurecida, não habilitada) e AppImage no Linux.
- **Arquivos compactados:** zip portátil no Windows, tarballs nos demais, cada um com `valkyr`, `valkyr-server`, as bibliotecas `valkyr-ffi` em `lib/` e o `valkyr.h` em `include/`.
- **Container:** `ghcr.io/kwy404/valkyr-server` para `linux/amd64` e `linux/arm64`, distroless, sem root, porta 7420, volume `/var/lib/valkyr`.
- **Verificação:** `SHA256SUMS` de todos os assets, `manifest.json` e `manifest.json.sig`, e atestados de procedência do build do GitHub (`gh attestation verify <file> --repo kwy404/valkyr`). A assinatura Authenticode e a notarização da Apple rodam quando os segredos de assinatura estão configurados.

Lista de assets: [`packaging/ASSETS.md`](packaging/ASSETS.md); assinatura: [`packaging/SIGNING.md`](packaging/SIGNING.md).

<p align="center"><img src="docs/assets/installer/04-components.png" alt="O app de instalação do valkyr na etapa de seleção de componentes" width="640"></p>

## Benchmarks

`cargo bench -p valkyr-core --bench tick`: tempo real gasto em `Engine::ingest` por jogador a cada tick do servidor, build release, uma thread, a melhor de três execuções de 30 s, em um AMD Ryzen 7 7800X3D (8 núcleos, 16 threads), 16 GB de RAM, Windows 10. Os jogadores correm em círculos por uma arena com 4 paredes, 13 caixas e 6 oclusores, enviam um frame por tick e atiram mais ou menos uma vez a cada dois segundos.

| Jogadores | 32 Hz | 64 Hz |
|---:|---:|---:|
| 10 | 4.8 us | 6.3 us |
| 32 | 13.2 us | 17.2 us |
| 64 | 33.2 us | 34.9 us |

O custo por jogador cresce com o número de jogadores porque as análises de informação e de mira olham para cada inimigo. Um servidor de 64 jogadores a 64 Hz gasta cerca de 2.2 ms de um núcleo por tick. Uma partida simulada completa de 120 s com 10 jogadores leva cerca de 30 ms para ser simulada e julgada.

## Compatibilidade

| | |
|---|---|
| Rust | MSRV 1.87 (edition 2021); a CI roda stable no Linux, Windows e macOS, e 1.87 no Linux |
| Servidor e CLI | Windows x64 e arm64, macOS Apple silicon e Intel, Linux x64 e arm64 (glibc), container para amd64 e arm64 |
| Sinais do cliente (`valkyr-sys`) | checagem de debugger no Windows, Linux e macOS; bit de hypervisor via CPUID em x86 e x86_64; breakpoints de hardware no Windows x86_64; janelas de overlay no Windows; lista de módulos e seção de código no Windows e Linux; checagens que uma plataforma não tem reportam `unsupported` |
| Engines | qualquer engine pela C ABI ou por HTTP; bindings para C, C++ (Unreal), C# (Unity, testado no .NET Framework 4.8.1) e GDScript (Godot 4, não testado) |
| Armazenamento | SQLite (padrão), PostgreSQL ou arquivos JSON |

## Estrutura do workspace

| Caminho | Crate | O que faz |
|---|---|---|
| [`crates/valkyr-core`](crates/valkyr-core) | `valkyr-core` | engine de detecção: eventos, detectores, modelos de mira, registro de confiança, política, culling, replay, quadro de revisão, checagens de conta |
| [`crates/valkyr-client`](crates/valkyr-client) | `valkyr-client` | auxiliares opcionais do cliente: protocolo de heartbeat, sessão, manifesto de integridade, valores protegidos, sinais de adulteração |
| [`crates/valkyr-sys`](crates/valkyr-sys) | `valkyr-sys` | as poucas chamadas auditadas ao sistema operacional feitas pelo cliente, só no processo atual |
| [`crates/valkyr-ffi`](crates/valkyr-ffi) | `valkyr-ffi` | C ABI (`cdylib`, `staticlib`) e `include/valkyr.h` |
| [`crates/valkyr-server`](crates/valkyr-server/README.md) | `valkyr-server` | o serviço e a CLI `valkyr`: API HTTP, moderação, júri, webhooks, armazenamento, métricas |
| [`examples/sim`](examples/sim/RESULTS.md) | `valkyr-sim` | simulador de partidas determinístico e avaliação |
| [`tools/valkyr-train`](tools/valkyr-train/README.md) | `valkyr-train` | treinador e avaliador com seed do modelo de mira de sequência |
| [`installer`](installer) | `valkyr-installer` | app de instalação com a marca, em modo usuário |
| [`bindings`](bindings) | | bindings e exemplos de C, C++, C# e Godot |
| [`integrations`](integrations/README.md) | | bridges no lado do servidor para jogos existentes |
| [`packaging`](packaging) | | arquivos de MSI, pkg, dmg, deb, rpm, AppImage, container e systemd |
| [`docs`](docs) | | o site, `openapi.json`, JSON Schemas, config de exemplo e dados de avaliação |
| [`site`](site), [`scripts`](scripts) | | código do site e script de build |
| [`guard`](guard/README.md) | | camadas opcionais no cliente: app de bandeja, agente local, scanner em tempo real e o sensor de kernel opcional (Windows KMDF, Linux eBPF) |
| [`plugins`](plugins/README.md) | | integrações prontas para 46 jogos e engines, incluindo roleplay de GTA V (ESX, QBCore, vRP), Minecraft, jogos de sobrevivência e ligas |
| [`dashboard`](dashboard/README.md) | | painel de administração para operadores, com modo demo que não precisa de servidor |

## FAQ

**O valkyr precisa de um driver de kernel ou de privilégios de administrador?**
Não. O core, o servidor, o SDK de cliente e o instalador do valkyr rodam em modo usuário. O único componente de kernel fica no projeto separado e opt in valkyr-guard.

**Os trapaceiros conseguem contornar o SDK de cliente?**
Sim, e isso é esperado. Qualquer coisa na máquina do jogador pode ser alterada pelo dono dela. A camada de cliente só aumenta o custo dos cheats casuais e acrescenta indícios; o servidor decide a partir do que observa.

**Ele vai banir meus jogadores automaticamente?**
Não de forma permanente. De fábrica, a ação automática mais forte é uma restrição temporária, ações de punição exigem duas regras independentes, e você pode manter tudo em `log` ou `review` enquanto ganha confiança.

**Ele pega wallhacks?**
Pelas estatísticas, na maioria das vezes não, como a avaliação mostra. A defesa eficaz é o culling no lado do servidor, para que o cliente nunca receba o que o jogador não pode ver, mais iscas para ESP.

**Qual é a precisão dele?**
Veja a [Avaliação](#avaliação): taxas de detecção por cheat e falsos positivos a cada 1000 partidas de jogadores honestos publicados, a partir de uma simulação reproduzível, com os limites declarados.

**Quais engines e jogos são suportados?**
Qualquer jogo cujo servidor consiga enviar eventos: Rust no mesmo processo, C, C++ e C# pela C ABI, todo o resto por HTTP. Veja [Engines e integrações](#engines-e-integrações).

**Que dados ele coleta sobre os jogadores?**
Os eventos de gameplay que o seu servidor já tem e, só se você incluir o SDK de cliente, os campos listados no [PRIVACY.md](PRIVACY.md).

**Posso hospedar eu mesmo? Existe um serviço hospedado?**
Você mesmo hospeda: um binário ou um container, com SQLite por padrão. Não existe serviço hospedado.

**Ele substitui o meu anti-cheat de cliente?**
Ele complementa. Veja [Quando o valkyr não basta](#quando-o-valkyr-não-basta).

## Site

O site é feito com [Monsoon](https://github.com/kwy404/monsoon), [Voodoo.js](https://github.com/kwy404/Voodoo.js) e [glyphfox](https://github.com/kwy404/glyphfox). O código fica em [`site/`](site), o gerador é o [`scripts/build-site.mjs`](scripts/build-site.mjs), e o resultado é servido a partir de [`docs/`](docs).

## Contribuição e segurança

Veja o [CONTRIBUTING.md](CONTRIBUTING.md) e o [CHANGELOG.md](CHANGELOG.md). Reporte vulnerabilidades em privado, como descrito no [SECURITY.md](SECURITY.md).

## Licença

Licenciado sob qualquer uma das opções

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

à sua escolha. A menos que você declare explicitamente o contrário, qualquer contribuição enviada intencionalmente por você para inclusão no trabalho, conforme definido na licença Apache-2.0, terá licença dupla como acima, sem quaisquer termos ou condições adicionais.

Copyright 2026 Alexandre Kohler.

## Marcas registradas

Os nomes de jogos, engines e plataformas pertencem aos seus respectivos donos e são usados apenas para descrever compatibilidade. O valkyr não tem vínculo com nenhum deles, nem é endossado ou patrocinado por eles.
