---
title: Inicio rápido
description: Instala valkyr, inicia el servidor con una configuración generada, envía tus primeros eventos y lee un veredicto, en unos cinco minutos.
---

## 1. Instalar

Elige una opción. Todas te dan los mismos dos programas, `valkyr` y `valkyr-server`, más la biblioteca de C.

- **App de instalación.** Descarga `valkyr-setup` para tu sistema desde la [última versión](https://github.com/kwy404/valkyr/releases/latest). Se instala solo para tu usuario, sin permisos de administrador, y verifica cada archivo contra el manifiesto firmado.
- **Paquete nativo.** MSI en Windows, pkg o dmg en macOS, AppImage, deb o rpm en Linux. Consulta [Descargas](home:#download).
- **Archivo comprimido.** Un zip o tar.gz por plataforma, para servidores y CI.
- **Contenedor.** `docker pull ghcr.io/kwy404/valkyr-server:latest`.
- **Desde el código fuente.** `cargo build --release -p valkyr-server` en una copia del repositorio.

Verifica la descarga con `SHA256SUMS` de la misma versión:

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

## 2. Escribe una configuración e inicia el servidor

@include site/snippets/quickstart.sh title=terminal lang=bash

`valkyr init` escribe un `valkyr.toml` comentado con claves de API aleatorias nuevas: una para el servidor de juego (`ingest`), una de lectura, una para un miembro del jurado, una de moderación y una de administración. Mantén el archivo en privado.

El endpoint de salud no necesita clave:

```json
{"status":"ok"}
```

## 3. Envía eventos desde tu servidor de juego

El servidor de juego envía lotes de eventos para una partida. Usa la clave `ingest` de `valkyr.toml`:

```sh
curl -s http://127.0.0.1:7420/v1/matches/m1/events \
  -H "Authorization: Bearer $VALKYR_INGEST_KEY" \
  -H "Content-Type: application/json" \
  -d '{"events":[{"type":"frame","player":7,"seq":1,"client_time_ms":0,"server_time_ms":30,"position":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0,"on_ground":true,"jump":false}]}'
```

La respuesta lista los veredictos que produjo el lote. Cada veredicto lleva la regla, un resumen de una línea, la evidencia con los valores observados y los límites, la confianza del jugador y la acción recomendada.

::: tip Usa un puente
Para un juego existente no tienes que escribir esto tú. Instala el puente para tu plataforma desde la sección Juegos; envía los eventos y aplica las acciones por ti.
:::

## 4. Lee lo que piensa valkyr

```sh
curl -s http://127.0.0.1:7420/v1/players/7/trust    -H "Authorization: Bearer $VALKYR_READ_KEY"
curl -s http://127.0.0.1:7420/v1/players/7/verdicts -H "Authorization: Bearer $VALKYR_READ_KEY"
```

Los puentes consultan `GET /v1/actions` para saber a qué jugadores advertir, expulsar o banear, o puedes recibir las mismas decisiones como [webhooks](doc:webhooks).

## 5. Activa las sanciones poco a poco

Empieza solo registrando. Observa los veredictos durante unos días, compáralos con lo que ven tus moderadores y luego deja que el puente actúe sobre `kick` y más adelante sobre `restrict`. Los bans permanentes quedan desactivados salvo que definas un umbral para ellos en [`engine.trust.policy`](doc:configuration#trust-and-policy).

## Pruébalo sin un juego

El simulador ejecuta partidas completas con jugadores legítimos y tramposos e imprime el informe:

```sh
valkyr simulate --seed 1 --matches 20
```
