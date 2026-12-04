[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
    <img src="assets/banner-light.svg" alt="valkyr: anti-cheat abierto para todos los juegos. Servidor primero; las capas de cliente y kernel son opcionales." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/kwy404/valkyr/actions/workflows/ci.yml"><img src="https://github.com/kwy404/valkyr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/valkyr-core"><img src="https://img.shields.io/crates/v/valkyr-core.svg" alt="crates.io valkyr-core"></a>
  <a href="https://docs.rs/valkyr-core"><img src="https://img.shields.io/docsrs/valkyr-core" alt="docs.rs"></a>
  <a href="#licencia"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="Licencia: MIT OR Apache-2.0"></a>
  <img src="https://img.shields.io/badge/MSRV-1.87-orange.svg" alt="MSRV 1.87">
</p>

**valkyr es un anti-cheat de código abierto para juegos multijugador, escrito en Rust.** Detecta trampas del lado del servidor: tu servidor de juego transmite lo que ya ocurre en una partida (movimiento, disparos, habilidades, economía, objetos) y valkyr responde con veredictos explicables construidos a partir de comprobaciones físicas, análisis forense de la puntería, un pequeño modelo de puntería con aprendizaje automático y una puntuación de confianza bayesiana. Se ejecuta solo en modo usuario, sin driver de kernel, sin componente de arranque y sin permisos de administrador, y funciona con cualquier motor mediante una biblioteca de Rust, una ABI de C o una API HTTP.

Sitio web y documentación: https://kwy404.github.io/valkyr/

> Estado: la versión 0.1.0 todavía no está etiquetada. Todo lo que describe este README corresponde al código de `main`. Los enlaces de descarga apuntan a los archivos que el flujo de publicación sube cuando exista la primera etiqueta; hasta entonces, compila desde el código fuente (consulta [Inicio rápido](#inicio-rápido)).

## Contenido

- [Por qué valkyr](#por-qué-valkyr)
- [Principios](#principios)
- [Niveles de protección](#niveles-de-protección)
- [Inicio rápido](#inicio-rápido)
- [Biblioteca de Rust](#biblioteca-de-rust)
- [Motores e integraciones](#motores-e-integraciones)
- [Arquitectura](#arquitectura)
- [Detectores](#detectores)
- [Modelo de puntería con aprendizaje automático](#modelo-de-puntería-con-aprendizaje-automático)
- [Evaluación](#evaluación)
- [Comparación por categoría](#comparación-por-categoría)
- [Cuando valkyr no es suficiente](#cuando-valkyr-no-es-suficiente)
- [Camino de adopción](#camino-de-adopción)
- [Bans, apelaciones y revisión comunitaria](#bans-apelaciones-y-revisión-comunitaria)
- [API del servidor y webhooks](#api-del-servidor-y-webhooks)
- [SDK de cliente y privacidad](#sdk-de-cliente-y-privacidad)
- [Instaladores y paquetes](#instaladores-y-paquetes)
- [Benchmarks](#benchmarks)
- [Compatibilidad](#compatibilidad)
- [Estructura del workspace](#estructura-del-workspace)
- [Preguntas frecuentes](#preguntas-frecuentes)
- [Sitio web](#sitio-web)
- [Licencia](#licencia)

## Por qué valkyr

Muchos sistemas anti-cheat son cerrados, se licencian por título, están atados a una plataforma o piden a los jugadores instalar un driver de kernel que no pueden inspeccionar, y muchas comunidades que administran sus propios servidores no pueden usarlos en absoluto. valkyr es para:

- **Estudios independientes** que lanzan un juego multijugador sin presupuesto para un anti-cheat comercial.
- **Servidores privados y comunitarios** (supervivencia, sandbox, shooters) cuyos operadores controlan el servidor pero no el cliente.
- **Comunidades de roleplay** que necesitan comprobaciones de economía, objetos y teletransporte más que de puntería.
- **Ligas y torneos** que quieren evidencia que puedan mostrar a jugadores y árbitros.
- **Estudios más grandes** que quieren una capa auditable del lado del servidor junto al anti-cheat de cliente que ya usan.

Lo que resuelve:

- Detecta las trampas que dejan rastro en lo que el servidor ya sabe: speed hacks, vuelo, teletransporte, noclip, scripts de bunny hop, fuego rápido, aimbots descarados y parcialmente humanizados, trigger bots, silent aim, impactos a través de muros, paquetes repetidos, manipulación del reloj, objetos duplicados y cambios de economía imposibles.
- Explica cada alerta con la regla, el valor medido y el límite, para que un moderador pueda comprobarla y un jugador pueda apelarla.
- Nunca confía en el cliente. El servidor de juego sigue siendo la autoridad, y las señales del lado del cliente solo suman peso.
- Le da al servidor herramientas para enviar menos: culling de visibilidad, culling de sonido, difuminado de posiciones y señuelos honeypot, para que un wallhack tenga menos que mostrar.

## Principios

- **Solo modo usuario.** valkyr nunca instala un driver de kernel, nunca necesita permisos de administrador, no tiene componente de arranque y nunca escanea archivos, procesos ni datos personales del jugador que no tengan relación con el juego. El nivel de kernel opcional vive en un proyecto separado y es voluntario para el jugador (consulta [Niveles de protección](#niveles-de-protección)).
- **La privacidad primero.** Todo lo que envía el SDK de cliente opcional está listado campo por campo en [PRIVACY.md](PRIVACY.md): claves aleatorias por sesión, hashes de la build y de los archivos propios del juego, y un puñado de estados de manipulación de sí o no. Sin identificadores de hardware, sin nombres de usuario, sin listas de procesos, sin capturas de pantalla.
- **Modelo de amenazas honesto.** Todo lo que está en la máquina del jugador puede ser evadido por su dueño. El servidor es la autoridad; las señales del cliente son pistas que suben un poco la sospecha y nunca deciden por sí solas. [THREAT-MODEL.md](THREAT-MODEL.md) explica qué detiene valkyr y qué no detiene ningún sistema.
- **Independiente del motor.** Los eventos son JSON simple o structs de Rust en metros y grados. Unity, Unreal, Godot, Bevy o un motor propio hablan todos la misma API.
- **Veredictos explicables.** Cada alerta nombra su regla, los valores observados y los límites; cada veredicto lista cuánto aportó cada regla a la probabilidad posterior.
- **Umbrales configurables.** Cada límite y cada peso de regla es un campo en `valkyr.toml` o en `valkyr_core::Config`.
- **Sin bans permanentes automáticos por defecto.** La política no tiene umbral de `ban` salvo que definas uno, la expulsión y las acciones más fuertes necesitan evidencia de al menos dos reglas independientes, la evidencia decae con una vida media de 30 minutos y los bans automáticos del servidor son temporales salvo que configures otra cosa.

## Niveles de protección

| Nivel | Dónde se ejecuta | Obligatorio | Qué es |
|---|---|---|---|
| Servidor | Tu servidor de juego y el servicio valkyr | Sí, esta es la defensa | Detectores, registro de confianza y política de `valkyr-core`; API HTTP, moderación, jurado de revisión y webhooks de `valkyr-server`; ayudas de culling y señuelos. |
| Cliente | Dentro del proceso del juego, modo usuario | Opcional | `valkyr-client`: heartbeats firmados, manifiesto de integridad de los archivos propios del juego, valores protegidos y algunas señales de manipulación. Encarece las trampas casuales y aporta pistas de bajo peso. |
| Kernel | Sistema operativo del jugador | Opcional, voluntario para el jugador | No forma parte de este repositorio. Solo mediante el componente separado [valkyr-guard](#valkyr-guard) (o un anti-cheat de cliente de terceros que ya distribuyas). valkyr nunca exige un driver. |

El nivel de servidor funciona solo. Que falte el nivel de cliente o de kernel nunca banea a nadie.

<a id="valkyr-guard"></a>
**valkyr-guard** es un proyecto separado con las capas del lado del cliente y del kernel: un escáner en tiempo real en modo usuario (`valkyr-scan`), un agente local, una app complementaria en la bandeja del sistema con una pantalla de consentimiento en cuatro idiomas y sensores de kernel opcionales (un driver KMDF para Windows, un sensor eBPF para Linux y un diseño con Endpoint Security para macOS). El sensor de kernel está desactivado por defecto; el jugador lo activa desde la app complementaria y puede quitarlo con un clic, y solo se ejecuta mientras corre un juego protegido. Sus hallazgos llegan a valkyr-server como sobres firmados con Ed25519 en `POST /v1/guard/signals` y se convierten en pistas `client.guard.*`; un veredicto construido solo con evidencia del cliente se queda en `review` salvo que el operador liste un tipo de señal como fuerte. valkyr-guard publica solo el código fuente y builds sin firmar: un estudio que quiera el nivel de kernel firma y distribuye su propio driver.

## Inicio rápido

1. **Descarga** el servidor para tu plataforma desde [Releases](https://github.com/kwy404/valkyr/releases/latest). Cada archivo conserva el mismo nombre entre versiones:

   | Plataforma | App de instalación | Paquete | Archivo comprimido |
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

   O compila desde el código fuente con Rust 1.87 o posterior: `cargo build --release -p valkyr-server --bins` (los binarios `valkyr` y `valkyr-server` quedan en `target/release`).

2. **Crea una configuración e inicia el servidor.**

   ```sh
   valkyr init     # writes valkyr.toml with five fresh random keys (ingest, read, review, moderator, admin)
   valkyr run      # listens on 127.0.0.1:7420
   ```

3. **Envía eventos.** Tu servidor de juego envía telemetría con la clave `ingest` de `valkyr.toml` (la clave de la entrada `game-server`). Este lote mueve al jugador 7 un metro cada 50 ms, 20 m/s frente a un límite de 7 m/s:

   ```sh
   INGEST_KEY=vk_...   # from valkyr.toml
   python3 -c 'import json; print(json.dumps({"events": [{"type": "frame", "player": 7, "seq": i + 1, "client_time_ms": i * 50, "server_time_ms": i * 50 + 30, "position": {"x": i, "y": 0, "z": 0}, "yaw": 0, "pitch": 0, "on_ground": True, "jump": False} for i in range(200)]}))' > batch.json
   curl -s -X POST http://127.0.0.1:7420/v1/matches/m1/events \
     -H "Authorization: Bearer $INGEST_KEY" -H "Content-Type: application/json" \
     --data-binary @batch.json
   ```

4. **Mira el veredicto.** La respuesta contiene cada veredicto del lote. Cada uno se explica solo (abreviado):

   ```json
   {"accepted":200,"verdicts":[{"player":7,"flags":[{"rule":"movement.speed","category":"movement",
     "summary":"averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance",
     "evidence":[{"name":"speed","observed":20.0,"limit":7.7,"unit":"m/s"}]}],
     "probability":0.712,"action":"review","reason":"review: probability 0.712 from 1 rule(s) (movement.speed)"}]}
   ```

   Una sola regla llega como mucho a `review`: la expulsión y las acciones más fuertes necesitan una segunda regla independiente. Consulta al jugador más tarde con la clave `read`: `curl -H "Authorization: Bearer $READ_KEY" http://127.0.0.1:7420/v1/players/7/trust`.

5. **Agrega un webhook.** En `valkyr.toml`, quita el comentario del bloque `[[webhooks]]` que escribió `valkyr init` (ya contiene un secreto aleatorio), apunta `url` a tu receptor y reinicia. Cada entrega va firmada; consulta [API del servidor y webhooks](#api-del-servidor-y-webhooks) para el código de verificación.

Los mismos pasos están en el sitio web: [Inicio rápido](https://kwy404.github.io/valkyr/docs/quick-start.html). Para Docker: `docker run -p 7420:7420 -v ./valkyr.toml:/etc/valkyr/valkyr.toml ghcr.io/kwy404/valkyr-server` con `bind = "0.0.0.0:7420"` y `state_dir = "/var/lib/valkyr"` en el archivo montado.

## Biblioteca de Rust

Un servidor de juego en Rust puede integrar el motor directamente, sin ningún servicio de por medio:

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

Salida (la evidencia de una sola regla se satura en tres veces su peso, así que la probabilidad se detiene en 0.713):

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

Otros puntos de entrada: `Engine::set_world` (colliders y oclusores del nivel para la línea de visión), `Engine::detect` (alertas en bruto sin el registro), `Engine::judge`, `Engine::match_reports`, `Engine::start_recording` y `Recording::replay` (el motor no lee ningún reloj ni fuente aleatoria, así que una grabación se repite con los mismos veredictos), `valkyr_core::visibility` (culling, audibilidad, difuminado de posiciones, colocación de señuelos) y `valkyr_core::review::ReviewBoard` (jurado). Consulta [la guía del SDK de Rust](https://kwy404.github.io/valkyr/docs/sdk-rust.html) y la documentación del crate.

## Motores e integraciones

| Motor o lenguaje | Cómo | Estado | Guía |
|---|---|---|---|
| Rust (Bevy, propio) | `valkyr-core` dentro del proceso | probado | [sdk-rust](https://kwy404.github.io/valkyr/docs/sdk-rust.html) |
| C, cualquier motor con una ABI de C | `valkyr-ffi` (`cdylib` y `staticlib`) y [`valkyr.h`](crates/valkyr-ffi/include/valkyr.h) | compilado y ejecutado con MSVC por `cargo test -p valkyr-ffi` | [bindings/c](bindings/c/README.md), [sdk-c](https://kwy404.github.io/valkyr/docs/sdk-c.html) |
| C++ y Unreal Engine | wrapper RAII de C++17 de solo encabezado `valkyr.hpp`, sin excepciones | compilado y ejecutado con MSVC; las notas de Unreal no se compilaron dentro de un proyecto de Unreal | [bindings/cpp](bindings/cpp/README.md), [sdk-cpp](https://kwy404.github.io/valkyr/docs/sdk-cpp.html) |
| C#, Unity y .NET | wrapper P/Invoke de un solo archivo `Valkyr.cs` | compilado y con prueba básica en .NET Framework 4.8.1; ejemplo de Unity sin probar | [bindings/csharp](bindings/csharp/README.md), [sdk-csharp](https://kwy404.github.io/valkyr/docs/sdk-csharp.html) |
| Godot 4 | puente en GDScript hacia valkyr-server por HTTP en el servidor dedicado | ejemplo sin probar | [bindings/godot](bindings/godot/README.md), [sdk-godot](https://kwy404.github.io/valkyr/docs/sdk-godot.html) |
| Cualquier cosa que hable HTTP | API JSON de valkyr-server | descripción del protocolo y ejemplos con curl | [integrations/http-bridge](integrations/http-bridge/README.md) |

Empieza por [Tu propio juego](https://kwy404.github.io/valkyr/docs/your-own-game.html) si escribes tú mismo el servidor del juego.

### Integraciones con juegos

Puentes del lado del servidor para juegos existentes, en [`integrations/`](integrations/README.md). Cada uno se ejecuta solo en el servidor de juego del propio operador; ninguno se ejecuta en las máquinas de los jugadores, lee la memoria del cliente del juego ni interactúa con el anti-cheat propio de un juego.

| | Juego | Puente | Estado | Guía |
|---|---|---|---|---|
| Shooter | Counter-Strike 2 | plugin de CounterStrikeSharp (C#, .NET 8) | ejemplo sin probar, conversión de unidades compilada y probada | [guía](https://kwy404.github.io/valkyr/docs/games/cs2-counterstrikesharp.html), [código](integrations/cs2-counterstrikesharp/README.md) |
| Sandbox | Minecraft (Paper) | plugin de Paper (Java 21) | ejemplo sin probar | [guía](https://kwy404.github.io/valkyr/docs/games/minecraft-paper.html), [código](integrations/minecraft-paper/README.md) |
| Supervivencia | Rust (Oxide/uMod) | plugin de Oxide (C#) | ejemplo sin probar | [guía](https://kwy404.github.io/valkyr/docs/games/rust-oxide.html), [código](integrations/rust-oxide/README.md) |
| Sandbox | Garry's Mod | addon de Lua del lado del servidor | ejemplo sin probar | [guía](https://kwy404.github.io/valkyr/docs/games/garrysmod.html), [código](integrations/garrysmod/README.md) |
| Roleplay | GTA V (FiveM) | recurso de servidor (Lua) | ejemplo sin probar | [guía](https://kwy404.github.io/valkyr/docs/games/fivem.html), [código](integrations/fivem/README.md) |
| MOBA | Juegos personalizados de Dota 2 | VScript de juego personalizado (Lua), solo juegos personalizados | ejemplo sin probar | [guía](https://kwy404.github.io/valkyr/docs/games/dota2-custom-games.html), [código](integrations/dota2-custom-games/README.md) |
| Cualquiera | Cualquier juego con HTTP | HTTP y JSON simples | descripción del protocolo | [guía](https://kwy404.github.io/valkyr/docs/games/http-bridge.html), [código](integrations/http-bridge/README.md) |

"Ejemplo sin probar" significa que el código sigue la API documentada de la plataforma pero todavía no se ejecutó contra el servidor real del juego; cada README lista qué hay que verificar.

Un catálogo más amplio vive en el proyecto separado [valkyr-integrations](https://github.com/kwy404/valkyr-integrations): 48 entradas que cubren motores de juego (Unity, Godot, Unreal, Bevy, Roblox), SDK (Node.js, Python, Go, Java, .NET), servidores Source y GoldSrc, servidores y proxies de Minecraft Java y Bedrock, juegos de supervivencia, frameworks de roleplay y webhooks de partidas de ligas, cada una con pasos de instalación en cuatro idiomas y una etiqueta de estado (pruebas superadas, compilación verificada, sin probar en un servidor real o solo documentación).

## Arquitectura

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

Cada alerta lleva un id de regla. Los valores por defecto de abajo vienen de `valkyr_core::Config::default()`; el peso es la razón de verosimilitud logarítmica por defecto en `trust.rule_llr`. Todos se pueden cambiar por juego.

| Regla | Qué mide | Valores por defecto clave | Peso |
|---|---|---|---:|
| `movement.speed` | velocidad horizontal media en una ventana, con margen para la latencia | `max_speed` 7.0 m/s, `speed_tolerance` 0.1, ventana de 500 a 1000 ms | 1.6 |
| `movement.teleport` | salto de posición sin una aparición autorizada por el servidor | `teleport_distance` 10 m | 2.0 |
| `movement.fly` | en el aire más tiempo del que permite la gravedad | `gravity` 20 m/s2, `hover_limit_ms` 450 | 2.2 |
| `movement.jump` | salto más alto de lo posible | `max_jump_height` 1.3 m, `height_tolerance` 0.25 | 1.5 |
| `movement.noclip` | trayectoria a través de colliders declarados | `collider_skin` 0.05 m | 2.2 |
| `movement.ground_spoof` | dice estar parado sobre la nada | `ground_spoof_frames` 20 | 0.8 |
| `movement.bhop` | saltos consecutivos con tiempos perfectos | `bhop_min_hops` 8, `bhop_perfect_ratio` 0.9 | 1.6 |
| `movement.invalid` | valores no finitos o malformados | | 2.0 |
| `view.pitch`, `view.spin` | pitch fuera de rango, rotación de spin bot | `max_pitch` 90 grados, `spin_degrees` 1800 en 600 ms | 3.0, 2.5 |
| `combat.fire_rate`, `combat.cooldown` | disparos o habilidades más rápidos que la tabla de armas | arma 0: 100 ms, tolerancia 8 ms, 3 infracciones; tolerancia de tiempo de recarga 50 ms | 2.2, 2.0 |
| `combat.hit_invalid`, `combat.range`, `combat.through_wall` | impactos declarados fuera de la hitbox rebobinada, más allá del alcance o a través de muros | rebobinado de hasta 400 ms, alcance 150 m, 3 impactos inválidos | 1.2, 1.5, 1.2 |
| `combat.silent_aim` | impacto en un objetivo lejos de donde miraba el jugador | `silent_aim_deg` 8 | 1.8 |
| `aim.snap` | saltos de vista grandes justo antes de un disparo | al menos 12 grados en como máximo 40 ms, 3 en 60 s | 2.0 |
| `aim.trigger` | dispara en cuanto la mira llega a un objetivo | retraso mediano por debajo de 45 ms en al menos 8 muestras | 2.5 |
| `aim.reaction` | tiempos de reacción inhumanos | mediana por debajo de 120 ms en al menos 8 muestras | 2.0 |
| `aim.model` | modelo logístico sobre 14 características de puntería por partida | probabilidad 0.97 después de 12 adquisiciones de objetivo | 2.5 |
| `aim.seq` | modelo de secuencias sobre el movimiento de la vista tick a tick (ver abajo) | agregado de 1.77 log odds después de 10 ventanas | 2.0 |
| `stats.outlier`, `aim.outlier` | muy lejos del rango de habilidad del jugador | z score 3.0, rangos de 250 de rating, 40 muestras | 1.2 |
| `info.wallhack` | seguir y apuntar de antemano a enemigos que el jugador no puede ver | puntuación 0.75 en al menos 600 frames ocultos y 6 apariciones | 2.6 |
| `info.decoy` | mirar un señuelo honeypot que solo se le envió a este jugador | dentro de 2.5 grados durante 8 frames, 2 episodios | 3.5 |
| `network.replay`, `network.clock_regress` | números de secuencia repetidos, reloj que va hacia atrás | ventana de repetición 64 | 1.6, 0.6 |
| `network.timescale` | reloj del cliente que corre rápido (speed hack) | tolerancia de deriva del 4% en 8 s | 2.5 |
| `network.rate` | más paquetes de los que permite la tasa de ticks | 90 Hz | 1.0 |
| `network.fake_lag` | paquetes retenidos y liberados en ráfagas con ventaja | 4 ráfagas, proporción 0.65 | 2.0 |
| `network.macro` | tiempos de disparo regulares de máquina | entropía por debajo de 1.2 bits en 16 disparos | 1.5 |
| `economy.negative`, `.ceiling`, `.gain`, `.rate`, `.desync`, `.dupe` | invariantes de dinero y objetos que declara el juego | reglas por recurso; comprobación de la cadena de saldos | 1.5 a 2.5 |
| `state.mismatch`, `state.bounds` | lo que declara el cliente frente a la verdad del servidor (munición, vida, tiempos de recarga) | 3 discrepancias en 10 s, tolerancia 0.5 o 2% | 1.4, 2.0 |
| `account.smurf`, `account.alt`, `account.linked`, `account.evasion` | comprobaciones de cuentas opcionales | desactivadas por defecto | 0.3 a 0.7 |
| `client.problem`, `client.signal`, `client.guard.*` | pistas del nivel de cliente (problemas de heartbeat, señales de manipulación, señales de guard) | limitadas a `review` cuando van solas | 0.3 a 1.0 |

Las señales de puntería aprendidas y correlacionadas (`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier`, `aim.reaction`) forman un grupo de evidencia: la más fuerte más la mitad de las demás, con un tope de 4.5 log odds, contadas como una sola fuente. La probabilidad previa es 0.02; la política actúa con probabilidad 0.10 (log), 0.60 (review), 0.85 (shadow queue), 0.97 (kick) y 0.995 (restrict, 1440 minutos), con `ban` desactivado. Lista completa con resúmenes: [Detectores](https://kwy404.github.io/valkyr/docs/detectors.html), todas las opciones: [Configuración](https://kwy404.github.io/valkyr/docs/configuration.html) y [`docs/config.example.toml`](docs/config.example.toml).

## Modelo de puntería con aprendizaje automático

`aim.seq` es una pequeña red convolucional temporal 1D incluida en `valkyr-core` ([`crates/valkyr-core/models/aim-seq.json`](crates/valkyr-core/models/aim-seq.json)). Se ejecuta dentro del motor sin ningún runtime externo.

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

Cada alerta nombra las ventanas y los canales de entrada que más subieron la puntuación (atribución por oclusión), para que un revisor pueda ver qué enfrentamientos parecían sospechosos.

Resultados del entrenador con datos reservados, en semillas separadas de las de entrenamiento y validación ([`docs/data/ml-eval.json`](docs/data/ml-eval.json)):

| Medida | Valor |
|---|---:|
| AUC por ventana, trampas de puntería frente a legítimos | 0.959 |
| AUC por partida de jugador, trampas de puntería frente a legítimos | 0.8582 |
| Partidas de jugadores legítimos por encima del umbral | 0 de 1408 (0 por cada 1000, límite superior del 95% 1.92) |
| Detectado en el umbral: aimbot descarado | 100% |
| Detectado en el umbral: triggerbot | 77.8% |
| Detectado en el umbral: aimbot humanizado | 45.8% |
| Detectado en el umbral: asistencia de FOV bajo | 25.0% |
| Calibración (ventanas): Brier score, log loss | 0.0728, 0.2384 |
| Inferencia, un hilo, release | unos 37.6 us por ventana |

Reprodúcelo (determinista, modelo idéntico byte a byte para la misma semilla con cualquier número de hilos, unos 35 s de trabajo en un equipo de escritorio de 16 hilos después de compilar):

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

Detalles del entrenamiento, opciones y entrada de etiquetas de los revisores: [tools/valkyr-train/README.md](tools/valkyr-train/README.md) y [Modelo de ML](https://kwy404.github.io/valkyr/docs/ml-model.html). El modelo logístico anterior `aim.model` (14 características estandarizadas) alcanza un AUC de prueba de 0.874 en el simulador.

Lo que puede ver: la forma de la puntería a lo largo del tiempo (suavizado, sobrepaso, tiempos frente al error de la mira). Lo que no puede ver: trampas de información (wallhack, radar, ESP), cualquier cosa que nunca cambie cómo apunta el jugador y asistencias de puntería tan sutiles que quedan dentro de la distribución legítima.

## Evaluación

Todos los números vienen de `cargo run -p valkyr-sim --release -- eval` con la semilla base 20261204 ([`examples/sim/RESULTS.md`](examples/sim/RESULTS.md), [`docs/data/eval.json`](docs/data/eval.json)): 300 partidas mixtas (7 jugadores legítimos y 3 tramposos en cada una) y 100 partidas solo con jugadores legítimos, de 120 s a 32 Hz con 10 jugadores, después de 40 partidas de calentamiento. Detección significa que el registro de confianza llegó a `review` o a una acción más fuerte dentro de la partida; el tiempo hasta la detección (TTD) se mide desde el momento en que se activó la trampa.

| Trampa | Partidas de jugador | Detección (review o más) | Alguna alerta | TTD mediano |
|---|---:|---:|---:|---:|
| aimbot descarado | 57 | 100.0% | 100.0% | 19.4 s |
| aimbot humanizado | 57 | 21.1% | 45.6% | 68.4 s |
| asistencia de FOV bajo | 57 | 1.8% | 21.1% | 70.9 s |
| triggerbot | 57 | 66.7% | 89.5% | 51.5 s |
| wallhack | 56 | 0.0% | 5.4% | - |
| wallhack encubierto | 56 | 0.0% | 3.6% | - |
| radar | 56 | 0.0% | 0.0% | - |
| ESP (con señuelos) | 56 | 3.6% | 28.6% | 58.4 s |
| speedhack | 56 | 100.0% | 100.0% | 17.0 s |
| vuelo | 56 | 100.0% | 100.0% | 22.4 s |
| teletransporte | 56 | 100.0% | 100.0% | 35.1 s |
| script de bhop | 56 | 96.4% | 100.0% | 40.4 s |
| fake lag | 56 | 5.4% | 58.9% | 72.9 s |
| frames repetidos | 56 | 100.0% | 100.0% | 20.1 s |
| cadencia de fuego | 56 | 85.7% | 100.0% | 33.9 s |
| duplicación de objetos | 56 | 100.0% | 100.0% | 25.3 s |

Falsos positivos en jugadores legítimos (partidas mixtas y partidas solo con legítimos, en conjunto):

| Arquetipo legítimo | Partidas de jugador | Review o más por cada 1000 | Alguna alerta por cada 1000 |
|---|---:|---:|---:|
| casual | 517 | 0.0 | 21.3 |
| promedio | 517 | 0.0 | 40.6 |
| hábil | 517 | 0.0 | 30.9 |
| profesional | 517 | 1.9 | 50.3 |
| mala conexión | 516 | 0.0 | 52.3 |
| salta con la rueda del ratón | 516 | 0.0 | 42.6 |
| **todos** | **3100** | **0.3** (1 de 3100) | **39.7** |

ROC por familia de detectores (positivos: tramposos de la familia, negativos: las 3100 partidas de jugadores legítimos):

- puntería, agregado del modelo de secuencias (el mayor entre los puntos de control): AUC 0.998
- puntería, probabilidad del modelo logístico de puntería: AUC 0.885
- puntería, evidencia de las reglas `aim.*`: AUC 0.800
- red, evidencia de las reglas `network.*`: AUC 0.908
- movimiento, evidencia de las reglas `movement.*`: AUC 0.875
- información, evidencia de las reglas `info.*`: AUC 0.527 (proporción de seguimiento oculto 0.514, proporción de apuntado previo 0.503)

Comprobación de smurfs (opcional): marcó las 12 series de smurfs, con una mediana en la quinta partida, y ninguna de las 36 series legítimas de cuentas nuevas.

**Lo que sigue siendo difícil:**

- **Aimbot humanizado y asistencia de FOV bajo.** Su puntería pasa por la misma cadena motora que la de una persona (suavizado, sobrepaso, ratón cuantizado). `aim.seq` lleva el aimbot humanizado a revisión en aproximadamente una de cada cinco partidas, pero la asistencia de FOV bajo casi nunca llega a revisión en una sola partida.
- **Wallhack, wallhack encubierto y radar.** Las características de información quedan cerca de un AUC de 0.5 en esta simulación: los jugadores legítimos también apuntan a los ángulos probables y a enemigos que oyeron. Estas trampas no se detectan aquí. El culling, que mantiene a los enemigos ocultos fuera del cliente, es la verdadera defensa.
- **ESP.** Un señuelo solo cuenta cuando el tramposo lo mira: aproximadamente uno de cada cinco jugadores con ESP recibe una alerta por partida y uno de cada veinte llega a revisión.
- **Triggerbot cerca de 100 ms** se solapa con los jugadores legítimos más rápidos; con `aim.seq`, dos de cada tres partidas llegan a revisión.
- **El fake lag** parece una mala conexión: recibe una alerta en aproximadamente el 59% de las partidas, rara vez revisión.
- **Ruido legítimo.** Aproximadamente 4 de cada 100 partidas de jugadores legítimos reciben alguna alerta (sobre todo coincidencias con señuelos y valores atípicos del rango); una partida de un jugador profesional entre 3100 llegó a revisión.
- **La simulación no es el mundo real.** El simulador se escribió junto con los detectores. Toma estos números como números de regresión y como una comprobación de cordura del modelo de evidencia, no como precisión en producción. Ejecuta valkyr en modo de solo registro en tus propios servidores antes de actuar en función de él.

## Comparación por categoría

Categorías, no productos. "Típico" describe la forma habitual de una categoría; cada producto es distinto.

| Criterio | Anti-cheats de cliente con kernel | Sistemas de ML en el servidor | Anti-cheats de cliente de ligas | Anti-cheats de servidor basados en plugins | valkyr |
|---|---|---|---|---|---|
| Costo | normalmente con licencia por título o incluido en una plataforma | normalmente un servicio comercial | normalmente gratis para los jugadores, lo paga la liga | a menudo gratis o de bajo costo | gratis, MIT OR Apache-2.0 |
| Código abierto, auditable | no | no | no | a veces | sí: código, modelo, entrenamiento y evaluación |
| Datos recopilados | visión amplia de la máquina mientras corre el juego | telemetría de juego | visión amplia de la máquina durante las partidas | eventos de juego de un solo juego | eventos de juego; el SDK de cliente opcional envía solo los campos de [PRIVACY.md](PRIVACY.md) |
| Driver de kernel, confianza del jugador | obligatorio, a veces cargado al arrancar | ninguno | a veces obligatorio | ninguno | ninguno; nivel de kernel solo mediante valkyr-guard, separado y voluntario |
| Plataformas | normalmente Windows primero | lado del servidor, cualquier cliente | normalmente Windows | un juego o software de servidor | servidores Windows, macOS y Linux; cualquier cliente |
| Tiempo de puesta en marcha | integración con un proveedor | integración con un proveedor | los jugadores instalan un cliente | instalar un plugin | lado del servidor en una tarde, puentes y SDK |
| Transparencia sobre falsos positivos | rara vez publicada | rara vez publicada | rara vez publicada | varía | ROC y FP por cada 1000 partidas legítimas publicados y reproducibles |
| Modelo de puntería con ML | varía | sí, cerrado | rara vez | rara vez | sí, abierto, reentrenable |
| Funciones de autoridad del servidor (culling, honeypots) | fuera de su alcance | a veces | fuera de su alcance | a veces | culling, culling de sonido, difuminado, señuelos |
| Revisión comunitaria | no | no | a veces por administradores | no | jurado integrado con control de precisión y de colusión |
| Webhooks y API | específicos del proveedor | específicos del proveedor | limitados | varía | API HTTP documentada, webhooks firmados, flujo SSE |
| Alojamiento propio | no | normalmente no | no | sí | sí, un solo binario o contenedor |
| Cobertura de juegos | títulos que lo integran | títulos que lo integran | juegos que admite la liga | un juego | cualquier juego cuyo servidor pueda enviar eventos |

## Cuando valkyr no es suficiente

> **Lee esto antes de depender solo de valkyr.**
>
> - **El hardware DMA** lee la memoria del juego desde una tarjeta PCIe; nada en la máquina lo ve.
> - **Las trampas de hipervisor** se ejecutan por debajo del sistema operativo.
> - **El hardware de puntería externo** (dispositivos de entrada que emulan un ratón, captura de video con visión artificial) produce una entrada que a la máquina le parece humana.
> - **La manipulación del cliente en juegos sin autoridad del servidor.** Si el cliente decide los impactos, las posiciones o el inventario y el servidor simplemente lo cree, ningún anti-cheat del lado del servidor puede distinguir la verdad de la mentira.
> - **Las trampas de información usadas con disciplina** (un radar en una segunda pantalla, jugando con puntería legítima) casi no dejan nada en la telemetría.
>
> valkyr solo detecta lo que cambia la forma en que juega una persona. Para subir el listón en el cliente, combínalo con un anti-cheat de cliente: mantén valkyr como la autoridad y la capa de evidencia del lado del servidor, reenvía los hallazgos del anti-cheat de cliente como pistas `client.*` (o `POST /v1/guard/signals`) y deja que el registro de confianza los pondere juntos. Primero haz que el servidor sea autoritativo y aplica culling a lo que el cliente no debe saber: eso elimina clases enteras de trampas en lugar de tener que detectarlas.

## Camino de adopción

1. **Lado del servidor en una tarde.** Ejecuta valkyr-server, envía frames y disparos desde tu servidor de juego o desde un puente, deja todas las acciones en `log` y observa los veredictos durante unos días.
2. **Actúa.** Activa las expulsiones y los bans temporales, los webhooks hacia tu canal de moderación, el jurado de revisión y las apelaciones. Agrega culling y señuelos donde tu juego lo permita.
3. **Nivel de cliente.** Incluye los heartbeats de `valkyr-client` en el juego: hacen visible la manipulación para el servidor en forma de pistas.
4. **Nivel de kernel opcional.** Solo para las colas competitivas, ofrece el sensor de kernel separado de valkyr-guard como opción voluntaria para el jugador, o conserva el anti-cheat de cliente que ya usas y envía sus hallazgos como pistas.

## Bans, apelaciones y revisión comunitaria

- **Acciones:** `log`, `review`, `shadow_queue`, `kick`, `restrict` (temporal), `ban` (desactivado salvo que se configure). Los moderadores también tienen advertencias y expulsiones (`POST /v1/warnings`, `POST /v1/kicks`).
- **Bans:** tipos `shadow` (el jugador sigue jugando, emparejado con otros sospechosos), `temporary` y `permanent`, con los alcances `global`, `game:<id>`, `server:<id>` y `league:<id>`. Cada ban guarda un paquete de evidencia: alertas recientes, señales de guard, ids de repetición, puntuaciones del modelo y el reporte de confianza.
- **Los bans automáticos** de la política de confianza son `temporary` por defecto y nunca `permanent` salvo que configures `[bans] auto = "permanent"`.
- **Oleadas de bans:** con `wave_mode = "interval"` o `"delay"`, los bans se ponen en cola y se activan juntos (más una variación aleatoria), para que los creadores de trampas no sepan qué build fue detectada.
- **Apelaciones:** `POST /v1/bans/{id}/appeals`, y luego un moderador confirma, revoca (levanta el ban y borra la confianza) o reduce. Con `appeal_jury = true`, cada apelación abre un caso de revisión.
- **Jurado de revisión comunitario:** 7 miembros del jurado por caso, al menos 5 votos, una mayoría calificada de 0.7, miembros ponderados por confianza y precisión pasada, votos ocultos, detección de colusión (`GET /v1/review/collusion`) y una página de revisión en `/review`. Los resultados pueden convertirse en etiquetas de entrenamiento.
- **Evasión de bans** (opcional): vínculos de cuentas y dispositivos guardados solo como hashes con sal, y una comprobación al unirse en `GET /v1/players/{id}/standing`.

Más información: [Bans y apelaciones](https://kwy404.github.io/valkyr/docs/bans-appeals.html), [Revisión comunitaria](https://kwy404.github.io/valkyr/docs/community-review.html).

## API del servidor y webhooks

Claves bearer con los roles `ingest`, `read`, `review`, `moderator` y `admin` (admin puede hacerlo todo); límites de solicitudes por clave (429 con `Retry-After`) e `Idempotency-Key` en cada POST. El contrato completo es [`docs/openapi.json`](docs/openapi.json) (OpenAPI 3.1), los cuerpos de los webhooks se describen en [`docs/schemas`](docs/schemas) y la [referencia de la API](https://kwy404.github.io/valkyr/docs/api.html) se genera a partir de ellos.

| Método | Ruta | Rol | Propósito |
|---|---|---|---|
| POST | `/v1/matches/{match_id}/events` | ingest | enviar telemetría, recibir veredictos |
| PUT | `/v1/matches/{match_id}/world` | ingest | declarar la geometría del nivel |
| POST | `/v1/matches/{match_id}/end` | ingest | terminar una partida |
| GET | `/v1/actions` | ingest | consultar la cola de sanciones con un cursor |
| GET | `/v1/players/{player}/trust` | read | reporte de confianza |
| GET | `/v1/players/{player}/verdicts` | read | historial de veredictos, del más reciente al más antiguo |
| GET | `/v1/players/{player}/evidence` | read | paquete de evidencia |
| POST | `/v1/players/{player}/clear` | admin | aceptar una apelación: borrar la confianza y el historial de veredictos |
| POST | `/v1/sessions` | ingest | abrir una sesión de heartbeat de cliente |
| POST | `/v1/sessions/{session_id}/heartbeat` | ingest | verificar un heartbeat |
| POST | `/v1/review/jurors` | admin | agregar o actualizar un miembro del jurado |
| POST, GET | `/v1/review/cases` | admin, review | abrir un caso, listar los casos de un miembro del jurado |
| GET | `/v1/review/cases/{case_id}` | review | caso y evidencia |
| POST | `/v1/review/cases/{case_id}/votes` | review | emitir un voto |
| POST | `/v1/review/cases/{case_id}/close` | admin | cerrar un caso |
| GET | `/v1/review/collusion` | admin | pares de miembros del jurado que votan juntos contra la mayoría |
| POST, GET | `/v1/bans` | moderator | banear a un jugador, listar los bans |
| GET, DELETE | `/v1/bans/{ban_id}` | moderator | ban con evidencia, quitar el ban |
| POST | `/v1/bans/{ban_id}/appeals` | moderator o ingest | presentar una apelación |
| GET | `/v1/appeals` | moderator | listar las apelaciones |
| POST | `/v1/appeals/{appeal_id}/decision` | moderator | confirmar, revocar o reducir |
| POST | `/v1/warnings`, `/v1/kicks` | moderator | advertir o expulsar a un jugador |
| GET | `/v1/waves` | moderator | estado de la oleada de bans |
| POST | `/v1/waves/run` | admin | ejecutar una oleada de bans ahora |
| POST | `/v1/links` | moderator o ingest | registrar un token de vínculo de cuenta (opcional) |
| GET | `/v1/players/{player}/links` | moderator | cuentas vinculadas |
| GET | `/v1/players/{player}/standing` | ingest o read | comprobación al unirse: bans vigentes y riesgo de evasión |
| POST | `/v1/guard/signals` | ingest | señales de guard firmadas (pistas) |
| GET | `/v1/stream` | read | flujo de Server-Sent Events en vivo |
| GET | `/v1/audit` | admin | últimas entradas del registro de auditoría |
| GET | `/v1/health` | ninguno | comprobación de salud |
| GET | `/metrics` | ninguno o token de métricas | métricas de Prometheus |
| GET | `/review` | ninguno (página; las llamadas a la API necesitan una clave review) | página web del jurado de revisión |

**Webhooks.** Tipos de evento: `verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`, `appeal.decided`, `guard.signal`; formato `json` o `discord`. Cada solicitud lleva `Valkyr-Event`, `Valkyr-Delivery` y

```text
Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
```

Las entregas fallidas (errores de red, 5xx, 429) se reintentan con espera exponencial. Solo los receptores `http://` se atienden de forma nativa (el servicio no tiene cliente TLS); pon un reenviador local o un proxy inverso con TLS delante de los receptores `https://`. Verifica la firma sobre el cuerpo crudo y rechaza las marcas de tiempo que se alejen más de cinco minutos. Un receptor completo en Node.js:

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

En Rust usa `valkyr_server::verify_signature`; desde una terminal, `valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F`. Más lenguajes: [Webhooks](https://kwy404.github.io/valkyr/docs/webhooks.html).

## SDK de cliente y privacidad

`valkyr-client` es la mitad opcional del lado del cliente: el juego crea una `ClientSession`, envía un `Hello` (clave ed25519 aleatoria por sesión, hash de la build, raíz del manifiesto) a través de su propio servidor de juego y responde a cada `Challenge` del servidor con un `Heartbeat` firmado. El servidor comprueba firmas, nonces, contadores, rotación de claves, la lista de builds permitidas, la raíz del manifiesto y la velocidad del reloj con `SessionVerifier`; los problemas y las señales detectadas se convierten en evidencia `client` de bajo peso, nunca en un veredicto por sí solas. También ofrece valores `Protected<T>` y señuelos `Canary` contra la edición de memoria.

El crate no tiene código `unsafe` (las pocas llamadas al sistema operativo viven en el crate auditado `valkyr-sys`, que solo mira el proceso actual). Nunca inyecta código, nunca abre ni lee otros procesos, nunca instala drivers y nunca escanea archivos más allá de los que el juego lista en su manifiesto. Las comprobaciones de módulos y overlays son opcionales y solo envían hashes. La lista exacta de cada campo, qué guarda el servidor y durante cuánto tiempo está en [PRIVACY.md](PRIVACY.md). Guía: [SDK de cliente](https://kwy404.github.io/valkyr/docs/client-sdk.html), ejemplo: [`crates/valkyr-client/examples/heartbeat.rs`](crates/valkyr-client/examples/heartbeat.rs).

## Instaladores y paquetes

- **App de instalación** (`valkyr-setup-*`): un instalador con marca propia en modo usuario (sin permisos de administrador, sin drivers, sin servicios). Descarga solo los componentes que elijas (servidor, CLI, SDK), verifica la firma ed25519 del manifiesto de la versión con una clave compilada dentro del binario, comprueba el SHA-256 de cada archivo y guarda un recibo para que la reparación, la actualización y la desinstalación toquen exactamente esos archivos. Disponible en inglés, portugués, español y japonés.
- **Paquetes nativos:** MSI por usuario en Windows (`%LOCALAPPDATA%\Programs\valkyr`, con `bin` agregado al PATH del usuario), `.pkg` y `.dmg` en macOS, `.deb` y `.rpm` (con una unidad de systemd reforzada, sin habilitar) y AppImage en Linux.
- **Archivos comprimidos:** zip portable en Windows y tarballs en los demás sistemas, cada uno con `valkyr`, `valkyr-server`, las bibliotecas de `valkyr-ffi` en `lib/` y `valkyr.h` en `include/`.
- **Contenedor:** `ghcr.io/kwy404/valkyr-server` para `linux/amd64` y `linux/arm64`, distroless, sin root, puerto 7420, volumen `/var/lib/valkyr`.
- **Verificación:** `SHA256SUMS` sobre todos los archivos, `manifest.json` y `manifest.json.sig`, y atestaciones de procedencia de la compilación de GitHub (`gh attestation verify <file> --repo kwy404/valkyr`). Authenticode y la notarización de Apple se ejecutan cuando están configurados los secretos de firma.

Lista de archivos: [`packaging/ASSETS.md`](packaging/ASSETS.md), firma: [`packaging/SIGNING.md`](packaging/SIGNING.md).

<p align="center"><img src="docs/assets/installer/04-components.png" alt="La app de instalación de valkyr en el paso de selección de componentes" width="640"></p>

## Benchmarks

`cargo bench -p valkyr-core --bench tick`: tiempo real en `Engine::ingest` por jugador y por tick del servidor, build release, un solo hilo, el mejor de tres ejecuciones de 30 s, en un AMD Ryzen 7 7800X3D (8 núcleos, 16 hilos), 16 GB de RAM, Windows 10. Los jugadores dan vueltas por una arena con 4 muros, 13 cajas y 6 oclusores, envían un frame por tick y disparan aproximadamente una vez cada dos segundos.

| Jugadores | 32 Hz | 64 Hz |
|---:|---:|---:|
| 10 | 4.8 us | 6.3 us |
| 32 | 13.2 us | 17.2 us |
| 64 | 33.2 us | 34.9 us |

El costo por jugador crece con el número de jugadores porque el análisis de información y de puntería mira a cada enemigo. Un servidor de 64 jugadores a 64 Hz gasta unos 2.2 ms de un núcleo por tick. Una partida simulada completa de 120 s con 10 jugadores tarda unos 30 ms en simularse y juzgarse.

## Compatibilidad

| | |
|---|---|
| Rust | MSRV 1.87 (edition 2021); la CI ejecuta stable en Linux, Windows y macOS, y 1.87 en Linux |
| Servidor y CLI | Windows x64 y arm64, macOS Apple silicon e Intel, Linux x64 y arm64 (glibc), contenedor para amd64 y arm64 |
| Señales del cliente (`valkyr-sys`) | comprobación de depurador en Windows, Linux y macOS; bit de hipervisor mediante CPUID en x86 y x86_64; breakpoints de hardware en Windows x86_64; ventanas overlay en Windows; lista de módulos y sección de código en Windows y Linux; las comprobaciones que una plataforma no tiene reportan `unsupported` |
| Motores | cualquier motor mediante la ABI de C o HTTP; bindings para C, C++ (Unreal), C# (Unity, probado en .NET Framework 4.8.1) y GDScript (Godot 4, sin probar) |
| Almacenamiento | SQLite (por defecto), PostgreSQL o archivos JSON |

## Estructura del workspace

| Ruta | Crate | Qué hace |
|---|---|---|
| [`crates/valkyr-core`](crates/valkyr-core) | `valkyr-core` | motor de detección: eventos, detectores, modelos de puntería, registro de confianza, política, culling, repetición, tablero de revisión, comprobaciones de cuentas |
| [`crates/valkyr-client`](crates/valkyr-client) | `valkyr-client` | ayudas opcionales para el cliente: protocolo de heartbeat, sesión, manifiesto de integridad, valores protegidos, señales de manipulación |
| [`crates/valkyr-sys`](crates/valkyr-sys) | `valkyr-sys` | las pocas llamadas al sistema operativo auditadas del cliente, solo sobre el proceso actual |
| [`crates/valkyr-ffi`](crates/valkyr-ffi) | `valkyr-ffi` | ABI de C (`cdylib`, `staticlib`) e `include/valkyr.h` |
| [`crates/valkyr-server`](crates/valkyr-server/README.md) | `valkyr-server` | el servicio y la CLI `valkyr`: API HTTP, moderación, jurado, webhooks, almacenamiento, métricas |
| [`examples/sim`](examples/sim/RESULTS.md) | `valkyr-sim` | simulador determinista de partidas y evaluación |
| [`tools/valkyr-train`](tools/valkyr-train/README.md) | `valkyr-train` | entrenador y evaluador con semilla del modelo de puntería de secuencias |
| [`installer`](installer) | `valkyr-installer` | app de instalación con marca propia en modo usuario |
| [`bindings`](bindings) | | bindings y ejemplos para C, C++, C# y Godot |
| [`integrations`](integrations/README.md) | | puentes del lado del servidor para juegos existentes |
| [`packaging`](packaging) | | archivos de MSI, pkg, dmg, deb, rpm, AppImage, contenedor y systemd |
| [`docs`](docs) | | el sitio web, `openapi.json`, JSON Schemas, configuración de ejemplo y datos de evaluación |
| [`site`](site), [`scripts`](scripts) | | fuentes del sitio web y script de compilación |
| [`guard`](guard/README.md) | | capas opcionales en el cliente: app de bandeja, agente local, escáner en tiempo real y el sensor de kernel opcional (Windows KMDF, Linux eBPF) |
| [`plugins`](plugins/README.md) | | integraciones listas para 46 juegos y motores, incluido el roleplay de GTA V (ESX, QBCore, vRP), Minecraft, juegos de supervivencia y ligas |
| [`dashboard`](dashboard/README.md) | | panel de administración para operadores, con modo demo que no necesita servidor |

## Preguntas frecuentes

**¿valkyr necesita un driver de kernel o permisos de administrador?**
No. El núcleo de valkyr, el servidor, el SDK de cliente y el instalador se ejecutan en modo usuario. El único componente de kernel está en el proyecto separado y voluntario valkyr-guard.

**¿Los tramposos pueden evadir el SDK de cliente?**
Sí, y es lo esperado. Todo lo que está en la máquina del jugador puede ser modificado por su dueño. El nivel de cliente solo encarece las trampas casuales y aporta pistas; el servidor decide a partir de lo que observa.

**¿Va a banear a mis jugadores automáticamente?**
No de forma permanente. De serie, la acción automática más fuerte es una restricción temporal, las acciones de sanción necesitan dos reglas independientes y puedes dejar todo en `log` o `review` mientras ganas confianza.

**¿Detecta wallhacks?**
Mayormente no mediante estadística, como muestra la evaluación. La defensa efectiva es el culling del lado del servidor, para que el cliente nunca reciba lo que el jugador no puede ver, más señuelos contra el ESP.

**¿Qué tan preciso es?**
Consulta [Evaluación](#evaluación): tasas de detección por trampa y falsos positivos por cada 1000 partidas de jugadores legítimos, publicados a partir de una simulación reproducible y con sus límites explicados.

**¿Qué motores y juegos admite?**
Cualquier juego cuyo servidor pueda enviar eventos: Rust dentro del proceso; C, C++ y C# mediante la ABI de C; todo lo demás por HTTP. Consulta [Motores e integraciones](#motores-e-integraciones).

**¿Qué datos recopila sobre los jugadores?**
Los eventos de juego que tu servidor ya tiene y, solo si incluyes el SDK de cliente, los campos listados en [PRIVACY.md](PRIVACY.md).

**¿Puedo alojarlo yo mismo? ¿Hay un servicio alojado?**
Lo alojas tú: un binario o un contenedor, con SQLite por defecto. No hay servicio alojado.

**¿Reemplaza a mi anti-cheat de cliente?**
Lo complementa. Consulta [Cuando valkyr no es suficiente](#cuando-valkyr-no-es-suficiente).

## Sitio web

El sitio web está construido con [Monsoon](https://github.com/kwy404/monsoon), [Voodoo.js](https://github.com/kwy404/Voodoo.js) y [glyphfox](https://github.com/kwy404/glyphfox). Las fuentes están en [`site/`](site), el generador es [`scripts/build-site.mjs`](scripts/build-site.mjs) y el resultado se sirve desde [`docs/`](docs).

## Contribuir y seguridad

Consulta [CONTRIBUTING.md](CONTRIBUTING.md) y [CHANGELOG.md](CHANGELOG.md). Reporta las vulnerabilidades en privado como se describe en [SECURITY.md](SECURITY.md).

## Licencia

Con licencia, a tu elección, bajo cualquiera de estas

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

Salvo que indiques expresamente lo contrario, cualquier contribución que envíes intencionalmente para su inclusión en la obra, tal como se define en la licencia Apache-2.0, tendrá la doble licencia indicada arriba, sin términos ni condiciones adicionales.

Copyright 2026 Alexandre Kohler.

## Marcas registradas

Los nombres de juegos, motores y plataformas pertenecen a sus respectivos dueños y se usan solo para describir la compatibilidad. valkyr no está afiliado a ninguno de ellos, ni cuenta con su respaldo o patrocinio.
