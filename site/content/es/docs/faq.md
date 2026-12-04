---
title: Preguntas frecuentes
description: Respuestas cortas sobre valkyr: drivers de kernel, falsos positivos, costo, juegos admitidos, Cheat Engine, almacenamiento, roleplay y cómo ayudar.
---

## ¿valkyr es un anti-cheat de kernel?

No por defecto. El nivel de servidor toma todas las decisiones y se ejecuta en modo usuario. El escáner de cliente se ejecuta dentro del proceso del juego sin permisos de administrador. El sensor de kernel (un driver KMDF en Windows que cada estudio firma, eBPF en Linux) está desactivado por defecto, solo se ejecuta después de que el jugador lo acepta desde la app de bandeja y solo aporta pistas que el servidor pondera. Consulta [niveles de protección](doc:protection-tiers).

## ¿De verdad un anti-cheat del lado del servidor puede detectar aimbots?

Los descarados, de inmediato; los humanizados, a lo largo de muchos enfrentamientos. La [evaluación](home:#eval) muestra las tasas por tipo de trampa en simulación, incluidas las que no detecta. Consulta el [modelo de ML](doc:ml-model) y el [modelo de amenazas](doc:threat-model).

## ¿Va a banear a mis mejores jugadores?

Está diseñado para no hacerlo. Las acciones de sanción necesitan evidencia de dos reglas o grupos independientes, las señales de puntería correlacionadas cuentan como una, la evidencia decae y los bans permanentes están desactivados salvo que los actives. Empieza en modo de solo registro y observa primero los veredictos.

## ¿Detecta Cheat Engine y DLL inyectadas?

Con la capa opcional valkyr-guard, reporta herramientas conocidas, handles de memoria ajenos, ediciones de código, hilos remotos y módulos mapeados manualmente como hallazgos firmados. Son pistas: el servidor sigue necesitando su propia evidencia antes de actuar.

## ¿Qué juegos admite?

Cualquier juego cuyo servidor controles: mediante un puente para un juego existente, el SDK para tu motor o HTTP simple. Consulta la sección Juegos de la barra lateral y [Tu propio juego](doc:your-own-game).

## ¿Funciona con servidores de roleplay de GTA V?

Sí, mediante recursos del lado del servidor para FiveM, RedM, alt:V y RAGE:MP. El recurso de roleplay para FiveM tiene adaptadores para ESX, QBCore, Qbox, ox_core y vRP, un firewall de eventos con honeypots y comprobaciones de economía.

## ¿Dónde se guardan los datos?

En tus máquinas: un único archivo SQLite por defecto, o una base de datos PostgreSQL compartida para una red de servidores. Consulta [Configuración](doc:configuration#storage).

## ¿Cuánto cuesta?

Nada. valkyr es de código abierto bajo MIT o Apache 2.0, lo alojas tú mismo y no hay ningún plan de pago.

## ¿Puedo usarlo junto a otro anti-cheat?

Sí. valkyr solo lee la telemetría del servidor, así que no entra en conflicto con un anti-cheat del lado del cliente. Muchos juegos deberían combinar ambos.

## ¿Cómo reporto un bug o una forma de evadirlo?

Abre un issue en [GitHub](https://github.com/kwy404/valkyr/issues). Si se trata de una evasión que hoy perjudicaría a los servidores, pide primero un canal privado en el issue en lugar de publicar los detalles.
