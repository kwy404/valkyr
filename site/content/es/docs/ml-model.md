---
title: Modelo de ML
description: Los dos modelos de puntería de valkyr-core: qué leen, cómo se entrenaron y evaluaron, y cómo el registro de confianza los combina con las reglas.
---

valkyr tiene dos modelos de puntería aprendidos. Ambos se ejecutan en Rust puro dentro de `valkyr-core`, ambos son deterministas y ambos producen alertas con evidencia como cualquier otra regla.

## aim.model: regresión logística sobre estadísticas de enfrentamiento

Para cada enfrentamiento (un objetivo se vuelve visible, el jugador apunta, quizá dispara) el motor calcula características resumidas: velocidad angular máxima, qué tan rápido se cierra el error hacia el objetivo, sobrepaso, tiempo hasta el primer disparo y más. Una regresión logística las convierte en una probabilidad.

@gen model-numbers

Las características y sus pesos:

@gen model-features

## aim.seq: un modelo de secuencias sobre el movimiento de la vista en bruto

Las estadísticas resumidas pierden la forma del movimiento. `aim.seq` la lee directamente.

1. **Cada tick del servidor se convierte en una fila** de 15 entradas: velocidades de yaw y pitch, velocidad y aceleración angular, la distancia a la cuadrícula del ratón, el ángulo con signo al enemigo visible más cercano en cada eje, su total y su velocidad de cambio, el ángulo en unidades del tamaño del enemigo, la visibilidad, si la vista está sobre el objetivo, el tiempo desde que apareció el enemigo, los disparos y los impactos declarados.
2. **Una ventana alrededor de cada enfrentamiento.** 64 ticks antes y 16 después de cada disparo o adquisición de objetivo.
3. **Una pequeña red convolucional temporal 1D** evalúa la ventana. La arquitectura, los pesos, la normalización y la calibración viven en un solo archivo JSON versionado.
4. **Calibrado, agregado, nunca solo.** Las puntuaciones de cada ventana se calibran con escalado de Platt ajustado sobre datos reservados, se recortan y se agregan por jugador y partida. La regla necesita un número mínimo de ventanas antes de poder dispararse.
5. **Explicado.** La evidencia lista las ventanas principales y las entradas que más pesaron: cuánto baja la puntuación cuando una entrada se reemplaza por su media de entrenamiento.

### Resultados con datos reservados

El entrenador `valkyr-train` construye el conjunto de datos a partir de partidas simuladas con semilla, entrena, elige el umbral de agregación sobre una partición de validación y evalúa sobre semillas que nunca vio.

@gen seq-fp

## El ensamble

`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier` y `aim.reaction` miden todos los mismos enfrentamientos. Contarlos como cinco testigos independientes sería un error, así que el registro de confianza los agrupa: la señal más fuerte más la mitad de cada una de las demás, con un tope de 4.5 log odds. El grupo cuenta como una sola fuente para las sanciones, así que una expulsión sigue necesitando un segundo tipo de evidencia distinto, como movimiento, información o economía.

## Lo que los modelos no pueden ver

- Una trampa que solo da información (un radar en una segunda pantalla) con una puntería perfectamente humana.
- Asistencias tan débiles que se quedan dentro de la distribución legítima. También dan poca ventaja.
- Cualquier cosa fuera de la telemetría que envía tu servidor.

Por eso las reglas, el culling y los señuelos importan tanto como los modelos. Consulta el [modelo de amenazas](doc:threat-model).

## Reentrenamiento

`tools/valkyr-train` usa semilla y es reproducible:

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

Los casos revisados por el jurado pueden volver como etiquetas, y un monitor de deriva compara las distribuciones de características en vivo con la referencia de entrenamiento.
