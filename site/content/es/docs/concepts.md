---
title: Conceptos
description: Eventos, alertas, evidencia, confianza y veredictos. Cómo valkyr convierte la telemetría en una decisión que puedes explicarle a un jugador.
---

## Eventos

El servidor de juego describe lo que pasó mediante eventos. Los principales:

| Evento | Qué dice |
|---|---|
| `frame` | La posición de un jugador, sus ángulos de vista, el contacto con el suelo y la entrada de salto en un tick del servidor. |
| `shot` | Un disparo con sus ángulos de vista, el objetivo al que dice acertar, el hueso y la latencia. |
| `ability`, `item`, `economy` | Uso de habilidades, objetos recogidos y gastados, cambios de dinero. |
| `sound`, `spawn`, `profile` | Sonidos que un jugador podía oír, apariciones y estadísticas del jugador a largo plazo. |
| `decoy` | Una entidad falsa que el servidor mostró a un solo jugador, para atrapar wallhacks. |
| `match_end` | Cierra una partida y sus estadísticas. |

La geometría del mundo (muros y otros colliders) se envía una vez por partida con `PUT /v1/matches/{match_id}/world`; es la base de las comprobaciones de línea de visión y de culling.

## Alertas y evidencia

Un detector que ve algo raro genera una **alerta** (flag). Una alerta tiene un id de regla como `movement.speed`, una severidad entre 0 y 1, un resumen corto y una lista de elementos de **evidencia**: qué se midió, el valor observado, el límite y la unidad. Una alerta nunca actúa por sí sola.

## Confianza

Cada jugador empieza con una probabilidad previa pequeña de hacer trampa (2 por ciento por defecto). Cada alerta suma una razón de verosimilitud logarítmica: el peso de evidencia de la regla escalado por la severidad de la alerta. La evidencia decae con una vida media (30 minutos por defecto), las alertas repetidas de una misma regla se saturan y las reglas correlacionadas se agrupan, para que cinco señales de puntería no cuenten como cinco testigos.

@gen llr

## Veredictos y acciones

La probabilidad posterior elige una acción según tu política. Los valores por defecto:

| Acción | Desde | Qué significa |
|---|---|---|
| `log` | 0.1 | Guardar la evidencia. |
| `review` | 0.6 | Enviar el caso a los moderadores o al jurado. |
| `shadow_queue` | 0.85 | Emparejar al jugador con otros sospechosos. |
| `kick` | 0.97 | Sacar al jugador de la partida. |
| `restrict` | 0.995 | Ban temporal, 1440 minutos por defecto. |
| `ban` | off | Ban permanente, solo si defines un umbral. |

Las acciones de sanción (`kick` y superiores) además necesitan evidencia de al menos dos reglas o grupos independientes (`min_rules_for_enforcement`). Un veredicto construido solo con señales del cliente se limita a `review`.

## Explicaciones

Cada reporte de confianza y cada veredicto lleva una explicación: cuántos log odds aportó cada regla y cada grupo. Eso es lo que le muestras a un jugador que pregunta por qué, y lo que lee un miembro del jurado antes de votar.

## Determinismo

El motor toma el tiempo de los eventos que envías y nunca lee un reloj ni un generador de números aleatorios. Graba una partida, repítela en cualquier lugar y obtendrás los mismos veredictos. El simulador y las tablas de evaluación de la página de inicio dependen de esto.
