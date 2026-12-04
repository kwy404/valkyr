---
title: API HTTP
description: La API HTTP v1 de valkyr-server, generada desde docs/openapi.json: cada endpoint, su rol, campos, respuestas y ejemplos listos para pegar.
---

valkyr-server habla JSON sobre HTTP en `127.0.0.1:7420` por defecto. Toda solicitud excepto `/v1/health` necesita `Authorization: Bearer <key>`, y cada clave tiene roles (consulta [Configuración](doc:configuration#api-keys)). La referencia de abajo se genera desde `docs/openapi.json`, que la suite de pruebas del servidor contrasta con las rutas reales.

::: note Convenciones
Los jugadores son ids numéricos que elige tu juego. Los tiempos están en milisegundos. Las escrituras aceptan un encabezado `Idempotency-Key`, así que una solicitud reintentada se aplica una sola vez. Los errores vuelven como `{"error": {"code": "...", "message": "..."}}` con un código estable, y con un encabezado `Retry-After` cuando superas el límite de solicitudes.
:::

## Línea de comandos

El mismo binario se comunica con un servidor en ejecución para las tareas de revisión:

@gen cli

@gen api
