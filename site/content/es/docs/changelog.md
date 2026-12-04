---
title: Registro de cambios
description: Qué cambió en valkyr, de lo más reciente a lo más antiguo. El proyecto todavía no publicó una versión; aquí se lista el trabajo en main.
---

valkyr todavía no tiene una versión etiquetada. Todo lo de abajo está en `main` y formará parte de la 0.1.0.

## Sin publicar

### Motor

- Detectores de movimiento, vista, combate, puntería, ventaja de información, tiempos de red, economía y comprobaciones del estado real del servidor.
- Registro de confianza bayesiano con decaimiento de la evidencia, saturación, agrupación de reglas correlacionadas y explicaciones por veredicto.
- Modelo logístico de puntería y el modelo de secuencias `aim.seq`, una pequeña red convolucional 1D con calibración y explicaciones por oclusión.
- Ayudas de culling, culling de sonido, difuminado de posiciones, señuelos y colocación de honeypots.
- Comprobaciones de cuentas opcionales: detección de smurfs, vínculos entre cuentas y evasión de bans a partir de huellas de juego.
- Grabación y repetición deterministas.

### Servidor

- valkyr-server con la API HTTP v1, claves de API con roles, límites de solicitudes y claves de idempotencia.
- Webhooks firmados para veredictos, acciones, revisiones, moderación y señales de guard.
- Jurado de revisión comunitario con precisión de cada miembro y detección de colusión.
- Advertencias, expulsiones, bans con alcance, shadow bans, oleadas de bans y apelaciones.
- Señales firmadas de valkyr-guard, un flujo de eventos en vivo y almacenamiento en SQLite y PostgreSQL.

### Bindings, integraciones y herramientas

- ABI de C con `valkyr.h`, y bindings para C++, C# y Godot.
- Puentes del lado del servidor para juegos existentes.
- Simulador determinista de partidas y evaluación, publicados en `docs/data/`.
- `valkyr-train`, un entrenador con semilla para el modelo de secuencias.
- App de instalación, paquetes nativos, archivos comprimidos y una imagen de contenedor en el flujo de publicación.
