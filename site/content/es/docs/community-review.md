---
title: Revisión comunitaria
description: Cómo funciona el jurado de revisión de valkyr: asignación de casos, votos ocultos, precisión del jurado, mayoría calificada y detección de colusión.
---

Algunos casos no son lo bastante claros para una máquina. valkyr-server puede ponerlos frente a un jurado de jugadores de confianza, como muchas comunidades ya hacen a mano, pero con la contabilidad resuelta por ti.

## Cómo avanza un caso

1. Un caso se abre con un paquete de evidencia: las alertas, la explicación de confianza y los ids de repetición que adjunte tu juego. Los casos los abre tu juego o tus moderadores con `POST /v1/review/cases`, y también se abre uno por cada apelación cuando `appeal_jury` está activado.
2. El tablero asigna un jurado de `jurors_per_case` miembros, de forma pseudoaleatoria pero determinista, y omite a los que ya tienen `max_open_cases_per_juror` casos abiertos.
3. Los miembros del jurado votan `cheating`, `clean` o `unsure`. Los votos permanecen ocultos hasta que el caso se cierra, para que nadie siga a la mayoría.
4. Cuando hay `min_votes` votos, el caso puede cerrarse. Un veredicto necesita una mayoría calificada ponderada (`supermajority`).

## Ponderación y precisión

Cada voto se pondera por la confianza que tu juego le da al miembro del jurado y por su precisión medida. La precisión se aprende de casos con respuesta conocida y de veredictos claros. Los miembros nuevos tienen `accuracy_grace` casos antes de que la precisión cuente; los que quedan por debajo de `min_juror_accuracy` dejan de recibir casos.

## Colusión

El tablero reporta los pares de miembros del jurado que votan juntos una y otra vez contra la mayoría (al menos `collusion_min_shared` casos compartidos), una señal habitual de brigading. Consulta `GET /v1/review/collusion`.

## Para los miembros del jurado

Los miembros del jurado usan una clave con el rol `review`, asociada a su id de jurado. Funcionan tanto la página integrada en `/review` como la CLI:

```sh
valkyr review list --juror 1
valkyr review show 42 --juror 1
valkyr review vote 42 cheating --juror 1
```

## Ajustes

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review
