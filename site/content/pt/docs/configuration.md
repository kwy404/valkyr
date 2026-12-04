---
title: Configuração
description: Todas as opções do valkyr.toml com tipo, padrão e significado, geradas a partir do código Rust para sempre bater com o binário.
---

`valkyr init` gera um `valkyr.toml` comentado. Campos ausentes mantêm os valores padrão e campos desconhecidos são rejeitados, então um erro de digitação falha de forma visível na inicialização em vez de ser ignorado. As tabelas desta página são geradas a partir do código Rust no momento do build.

::: tip Segredos
Mantenha API keys, segredos de webhook e a senha do banco de dados fora do controle de versão. A URL do banco pode vir de `VALKYR_DATABASE_URL` em vez do arquivo.
:::

## Servidor

Listener, limites e persistência.

@gen config crates/valkyr-server/src/config.rs ServerSection prefix=server

## API keys {#api-keys}

Uma entrada `[[keys]]` por cliente da API. Papéis: `ingest` (enviar telemetria, sessões de cliente, consultar ações), `read` (confiança, vereditos, evidências), `review` (endpoints do júri), `moderator` (banimentos, avisos, kicks, recursos, vínculos) e `admin` (tudo).

@gen config crates/valkyr-server/src/config.rs KeyConfig prefix=keys

## Webhooks

Uma entrada `[[webhooks]]` por receptor. Veja [Webhooks](doc:webhooks) para a assinatura.

@gen config crates/valkyr-server/src/config.rs WebhookConfig prefix=webhooks

## Armazenamento {#storage}

@gen config crates/valkyr-server/src/config.rs StorageSection prefix=storage

## Júri de revisão

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review

## Banimentos

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans

## Vínculos entre contas

@gen config crates/valkyr-server/src/config.rs LinksSection prefix=links

## Sinais do guard

@gen config crates/valkyr-server/src/config.rs GuardSection prefix=guard

## Stream ao vivo

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream

## Sessões de cliente

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## Engine {#engine}

Tudo dentro de `[engine]` configura o `valkyr-core`.

@gen config crates/valkyr-core/src/config.rs Config prefix=engine

### Confiança e política {#trust-and-policy}

@gen config crates/valkyr-core/src/trust.rs TrustConfig prefix=engine.trust

@gen config crates/valkyr-core/src/trust.rs Policy prefix=engine.trust.policy

### Movimento

@gen config crates/valkyr-core/src/movement.rs MovementConfig prefix=engine.movement

### Combate

@gen config crates/valkyr-core/src/combat.rs CombatConfig prefix=engine.combat

### Mira

@gen config crates/valkyr-core/src/aim.rs AimConfig prefix=engine.aim

### Informação

@gen config crates/valkyr-core/src/info.rs InfoConfig prefix=engine.info

### Rede

@gen config crates/valkyr-core/src/network.rs NetworkConfig prefix=engine.network

### Economia

@gen config crates/valkyr-core/src/economy.rs EconomyConfig prefix=engine.economy

### Visibilidade

@gen config crates/valkyr-core/src/visibility.rs CullConfig prefix=engine.visibility

### Verdade do servidor

@gen config crates/valkyr-core/src/state.rs StateConfig prefix=engine.state

### População e contas

@gen config crates/valkyr-core/src/config.rs PopulationConfig prefix=engine.population

@gen config crates/valkyr-core/src/config.rs AccountConfig prefix=engine.accounts

## O exemplo completo

Este é o `docs/config.example.toml`, o arquivo em que o `valkyr init` se baseia.

@gen example-config
