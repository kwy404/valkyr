---
title: Niveles de protección
description: Las tres capas de valkyr: el nivel de servidor que decide, el escáner de cliente dentro del juego y el sensor de kernel opcional que acepta el jugador.
---

valkyr protege un juego con hasta tres capas. El operador del servidor elige, por juego, qué capas espera. El jugador elige si la capa de kernel puede ejecutarse en su máquina.

| Nivel | Dónde se ejecuta | Por defecto | ¿Decide algo? |
| --- | --- | --- | --- |
| 1, servidor | junto a tu servidor de juego | siempre activo | sí, es el único nivel que decide |
| 2, escáner de cliente | dentro del proceso del juego, modo usuario | activo cuando el juego incluye el cliente | no, reporta hallazgos firmados |
| 3, sensor de kernel | kernel del sistema operativo | desactivado, el jugador lo acepta | no, reporta lotes firmados |

Cada señal de cliente y de kernel tiene un tope de severidad (como máximo 0.6), así que la evidencia del cliente por sí sola nunca llega al rango en el que actúa una política. El servidor necesita primero su propia evidencia. Consulta [conceptos](doc:concepts) para ver cómo encajan la severidad, la confianza y la política.

## Nivel 1: el servidor

`valkyr-core` y `valkyr-server` leen lo que tu servidor de juego ya sabe: movimiento, disparos, puntería, tiempos y economía. Generan alertas con un id de regla, una severidad y los números que las respaldan, mantienen el registro de confianza, abren casos de revisión y verifican todo lo que envían los otros dos niveles. El nivel 1 nunca es opcional. Consulta [detectores](doc:detectors) y el [modelo de ML](doc:ml-model).

## Nivel 2: el escáner de cliente

`valkyr-client` aporta heartbeats firmados y un manifiesto de integridad del juego. `valkyr-scan` agrega detección en tiempo real dentro del proceso del juego. Nunca banea, expulsa ni bloquea: envía hallazgos tipados y firmados, y el servidor los pondera.

| Pasada | Intervalo | Qué revisa |
| --- | --- | --- |
| línea base | una vez al iniciar | mapa de módulos, hashes de sección, tablas de importación y exportación, prólogos de las exportaciones vigiladas |
| rápida | cada 5 s | módulos nuevos, hilos ajenos, prólogos, registros de depuración, excepciones, depurador |
| profunda | cada 30 s con una variación del 40 por ciento | hashes de sección por bloques, memoria ejecutable sin respaldo, patrones del paquete, procesos, handles, ventanas, drivers |

Lo que eso detecta en la práctica:

- **Cheat Engine y herramientas similares**: un proceso o una ventana de una herramienta conocida del paquete firmado, u otro proceso que tiene un handle de memoria al juego.
- **Ediciones de memoria**: secciones de código o de datos de solo lectura modificadas, detectadas por los hashes por bloques. La variación en los tiempos y el orden aleatorio de los bloques hacen difícil restaurar los bytes justo antes de una comprobación.
- **Inyección**: módulos sin firma o en posiciones extrañas, imágenes PE en memoria sin archivo, hilos que empiezan en LoadLibrary o fuera de cualquier módulo, hooks en línea y tablas de importación o exportación modificadas.
- **Depuradores y tracers**: un depurador conectado, breakpoints de hardware, excepciones inesperadas, ptrace en Linux.

Los nombres locales (rutas de módulos, nombres de procesos, clases de ventana) nunca salen de la máquina en texto claro. Un hallazgo lleva un id de entrada del paquete, como `cheat_engine`, o un hash con sal por sesión. Consulta [privacidad](doc:privacy).

## Nivel 3: el sensor de kernel

Desactivado por defecto. El jugador lo activa desde una pantalla de consentimiento en la app de bandeja que explica exactamente qué hace, y lo quita con un clic. Solo se arma mientras se ejecuta un juego protegido.

| Plataforma | Mecanismo | Qué hace |
| --- | --- | --- |
| Windows | driver KMDF, inicio bajo demanda | retira los permisos de lectura, escritura e hilos de los handles que otros procesos abren hacia el juego, reporta hilos remotos y cargas de drivers |
| Linux | eBPF LSM y tracepoints | impide que ptrace se adjunte y el acceso a la memoria del juego desde otros procesos, reporta los intentos |
| macOS | extensión de Endpoint Security | por ahora solo existe el diseño |

El driver de Windows nunca engancha ni modifica nada, nunca se oculta, nunca lee archivos ni la memoria del juego y nunca usa la red. Cada estudio firma y distribuye su propio driver; el proyecto publica solo el código fuente y builds sin firmar.

## La política del juego

```toml
[[game]]
id = "arena"
name = "Arena"
minimum_tier = 2          # 1 or 2
kernel = "optional"       # "off", "optional" or "required"
kernel_bonus = true       # optional only: lower suspicion floor with tier 3
```

- `kernel = "off"`: el sensor nunca se arma para este juego.
- `kernel = "optional"`: los jugadores pueden aceptarlo; a nadie se le niega el acceso sin él.
- `kernel = "required"`: solo se admite a jugadores con el sensor armado. Si lo exiges para las partidas clasificatorias, mantén una cola casual en la que sea opcional.

Que falte un nivel nunca banea a nadie. Como mucho, permite que un servidor se niegue a iniciar una partida cuando el operador exige ese nivel.

## Lo que ningún nivel detiene

Las trampas de hardware (tarjetas DMA, dispositivos de puntería externos) y las de hipervisor operan por debajo de todo lo que el cliente o el kernel pueden ver. El servidor sigue viendo su efecto sobre la puntería y la información a lo largo de muchos enfrentamientos. El [modelo de amenazas](doc:threat-model) las enumera con honestidad.
