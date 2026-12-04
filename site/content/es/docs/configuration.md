---
title: Configuración
description: Cada opción de valkyr.toml con su tipo, valor por defecto y significado, generada desde el código Rust para que siempre coincida con el binario.
---

`valkyr init` escribe un `valkyr.toml` comentado. Los campos que faltan conservan su valor por defecto y los campos desconocidos se rechazan, así que un error de escritura falla de forma visible al iniciar en lugar de ignorarse. Las tablas de esta página se generan desde el código Rust al compilar el sitio.

::: tip Secretos
Mantén las claves de API, los secretos de los webhooks y la contraseña de la base de datos fuera del control de versiones. La URL de la base de datos puede venir de `VALKYR_DATABASE_URL` en lugar del archivo.
:::

## Servidor

Escucha, límites y persistencia.

@gen config crates/valkyr-server/src/config.rs ServerSection prefix=server

## Claves de API {#api-keys}

Una entrada `[[keys]]` por cliente que llama. Roles: `ingest` (enviar telemetría, sesiones de cliente, consultar acciones), `read` (confianza, veredictos, evidencia), `review` (endpoints del jurado), `moderator` (bans, advertencias, expulsiones, apelaciones, vínculos) y `admin` (todo).

@gen config crates/valkyr-server/src/config.rs KeyConfig prefix=keys

## Webhooks

Una entrada `[[webhooks]]` por receptor. Consulta [Webhooks](doc:webhooks) para la firma.

@gen config crates/valkyr-server/src/config.rs WebhookConfig prefix=webhooks

## Almacenamiento {#storage}

@gen config crates/valkyr-server/src/config.rs StorageSection prefix=storage

## Jurado de revisión

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review

## Bans

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans

## Vínculos entre cuentas

@gen config crates/valkyr-server/src/config.rs LinksSection prefix=links

## Señales de guard

@gen config crates/valkyr-server/src/config.rs GuardSection prefix=guard

## Flujo en vivo

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream

## Sesiones de cliente

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## Motor {#engine}

Todo lo que está bajo `[engine]` configura `valkyr-core`.

@gen config crates/valkyr-core/src/config.rs Config prefix=engine

### Confianza y política {#trust-and-policy}

@gen config crates/valkyr-core/src/trust.rs TrustConfig prefix=engine.trust

@gen config crates/valkyr-core/src/trust.rs Policy prefix=engine.trust.policy

### Movimiento

@gen config crates/valkyr-core/src/movement.rs MovementConfig prefix=engine.movement

### Combate

@gen config crates/valkyr-core/src/combat.rs CombatConfig prefix=engine.combat

### Puntería

@gen config crates/valkyr-core/src/aim.rs AimConfig prefix=engine.aim

### Información

@gen config crates/valkyr-core/src/info.rs InfoConfig prefix=engine.info

### Red

@gen config crates/valkyr-core/src/network.rs NetworkConfig prefix=engine.network

### Economía

@gen config crates/valkyr-core/src/economy.rs EconomyConfig prefix=engine.economy

### Visibilidad

@gen config crates/valkyr-core/src/visibility.rs CullConfig prefix=engine.visibility

### Verdad del servidor

@gen config crates/valkyr-core/src/state.rs StateConfig prefix=engine.state

### Población y cuentas

@gen config crates/valkyr-core/src/config.rs PopulationConfig prefix=engine.population

@gen config crates/valkyr-core/src/config.rs AccountConfig prefix=engine.accounts

## El ejemplo completo

Este es `docs/config.example.toml`, el archivo en el que se basa `valkyr init`.

@gen example-config
