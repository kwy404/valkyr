/* Static knowledge the dashboard shows next to server data: the detector
   catalog (rule names exactly as valkyr-core emits them), units, safe
   threshold ranges and the false positive model, plus integrations. */
(function () {
  'use strict';
  var VK = window.VK;

  // dir 'above': values over the threshold fire the rule; 'below': under it.
  // fp0 is the share of clean players flagged per match at the default
  // threshold, k how fast that share falls as the threshold gets stricter.
  // These defaults come from valkyr's simulation (examples/sim); the server
  // can replace them with a measured curve (see API-NEEDS.md).
  var R = function (id, cat, icon, unit, dir, def, min, max, step, fp0, k) {
    return { id: id, cat: cat, icon: icon, unit: unit, dir: dir, def: def, min: min, max: max, step: step, fp0: fp0, k: k };
  };
  VK.RULES = [
    R('movement.speed', 'movement', 'running-shoe', 'm/s', 'above', 7.5, 5, 15, 0.1, 0.00004, 1.8),
    R('movement.fly', 'movement', 'arrow-up', 's', 'above', 2.5, 1, 6, 0.1, 0.00002, 1.5),
    R('movement.teleport', 'movement', 'zap', 'm', 'above', 4, 2, 10, 0.1, 0.00001, 1.2),
    R('movement.noclip', 'movement', 'ghost', 'cm', 'above', 12, 4, 40, 1, 0.00003, 0.15),
    R('movement.bhop', 'movement', 'route', 'hops', 'above', 6, 3, 15, 1, 0.0006, 0.55),
    R('view.pitch', 'view', 'eye', 'deg', 'above', 0.5, 0, 5, 0.1, 0.000001, 2),
    R('view.spin', 'view', 'rotate-ccw', 'deg/s', 'above', 3600, 1500, 7200, 50, 0.00005, 0.0012),
    R('aim.snap', 'aim', 'target', 'snaps', 'above', 4, 2, 12, 1, 0.0009, 0.7),
    R('aim.trigger', 'aim', 'timer', 'ms', 'below', 35, 10, 120, 1, 0.0007, 0.06),
    R('aim.reaction', 'aim', 'zap', 'ms', 'below', 120, 60, 250, 1, 0.0011, 0.035),
    R('aim.model', 'aim', 'brain', 'p', 'above', 0.92, 0.5, 0.995, 0.005, 0.0008, 22),
    R('combat.fire_rate', 'combat', 'flame', '%', 'above', 8, 2, 30, 1, 0.0002, 0.25),
    R('combat.range', 'combat', 'locate', 'm', 'above', 10, 2, 50, 1, 0.0001, 0.12),
    R('combat.through_wall', 'combat', 'layers', 'hits', 'above', 2, 1, 8, 1, 0.0003, 0.8),
    R('combat.silent_aim', 'combat', 'scan', 'deg', 'above', 25, 8, 60, 1, 0.00006, 0.09),
    R('info.wallhack', 'information', 'eye-off', 'ratio', 'above', 0.55, 0.3, 0.9, 0.01, 0.0012, 12),
    R('info.decoy', 'information', 'ghost', 'hits', 'above', 2, 1, 6, 1, 0.00008, 1.1),
    R('network.timescale', 'network', 'clock', '%', 'above', 4, 1, 15, 0.5, 0.0003, 0.5),
    R('network.fake_lag', 'network', 'wifi', 'score', 'above', 0.7, 0.3, 1, 0.01, 0.002, 9),
    R('network.macro', 'network', 'keyboard', 'score', 'above', 0.97, 0.85, 0.999, 0.001, 0.0005, 60),
    R('economy.dupe', 'economy', 'copy', 'items', 'above', 1, 1, 5, 1, 0.00001, 1.5),
    R('economy.gain', 'economy', 'trending-up', 'x', 'above', 5, 2, 20, 0.5, 0.0002, 0.35),
    R('account.smurf', 'account', 'user-circle', 'z', 'above', 3.5, 2, 6, 0.1, 0.002, 1.4),
    R('account.alt', 'account', 'link', 'score', 'above', 0.8, 0.5, 0.99, 0.01, 0.003, 10),
    R('client.signal', 'client', 'shield-alert', 'events', 'above', 3, 1, 10, 1, 0.0004, 0.6)
  ];
  VK.RULE = {};
  VK.RULES.forEach(function (r) { VK.RULE[r.id] = r; });
  VK.CATEGORIES = ['aim', 'combat', 'movement', 'view', 'information', 'network', 'economy', 'account', 'client'];
  VK.CAT_COLOR = { aim: 'red', combat: 'orange', movement: 'cyan', view: 'blue', information: 'violet', network: 'gold', economy: 'green', account: 'steel', client: 'violet', custom: 'steel' };
  VK.CAT_ICON = { aim: 'target', combat: 'sword', movement: 'running-shoe', view: 'eye', information: 'eye-off', network: 'wifi', economy: 'coins', account: 'user-circle', client: 'shield-alert', custom: 'puzzle' };

  // Estimated share of clean players a rule would flag at threshold v.
  VK.fpRate = function (rule, v) {
    var d = rule.dir === 'below' ? v - rule.def : rule.def - v;
    return VK.clamp(rule.fp0 * Math.exp(rule.k * d), 1e-7, 0.5);
  };

  // Estimated share of clean players whose posterior crosses a policy level.
  VK.policyFp = function (p, minRules) {
    if (p === null || p === undefined) return 0;
    var base = 0.03 * Math.pow((1 - p) / p, 1.3);
    return VK.clamp(base / Math.max(1, (minRules || 1) * 1.5), 1e-7, 0.5);
  };

  VK.POLICY_LEVELS = ['log', 'review', 'shadow_queue', 'kick', 'restrict', 'ban'];
  VK.DEFAULT_POLICY = { log: 0.1, review: 0.6, shadow_queue: 0.85, kick: 0.97, restrict: 0.995, ban: null, restrict_minutes: 1440, min_rules_for_enforcement: 2 };

  // Features of the bundled aim model (crates/valkyr-core/models/aim.json).
  VK.AIM_FEATURES = ['snap_rate', 'trigger_delay_ms', 'reaction_ms', 'overshoot_ratio', 'submovements', 'vel_cv', 'fitts_r2', 'headshot_ratio'];

  // Integrations shipped in the valkyr repository (integrations/ and bindings/).
  VK.PLUGINS = [
    { id: 'c-abi', name: 'C and C++ ABI', icon: 'code', lang: 'C, C++17', status: 'tested', path: 'bindings/c' },
    { id: 'csharp', name: 'Unity and .NET', icon: 'cube', lang: 'C#', status: 'tested', path: 'bindings/csharp' },
    { id: 'godot', name: 'Godot 4', icon: 'gamepad', lang: 'GDScript', status: 'example', path: 'bindings/godot' },
    { id: 'http', name: 'HTTP bridge', icon: 'network', lang: 'any', status: 'tested', path: 'integrations/http-bridge' },
    { id: 'cs2', name: 'CounterStrikeSharp', icon: 'target', lang: 'C# (.NET 8)', status: 'example', path: 'integrations/cs2-counterstrikesharp' },
    { id: 'paper', name: 'Minecraft Paper', icon: 'package', lang: 'Java 21', status: 'example', path: 'integrations/minecraft-paper' },
    { id: 'oxide', name: 'Oxide and uMod', icon: 'puzzle', lang: 'C#', status: 'example', path: 'integrations/rust-oxide' },
    { id: 'gmod', name: 'Garry\'s Mod', icon: 'gears', lang: 'Lua', status: 'example', path: 'integrations/garrysmod' },
    { id: 'fivem', name: 'FiveM', icon: 'car-front', lang: 'Lua', status: 'example', path: 'integrations/fivem' },
    { id: 'dota', name: 'Dota 2 custom games', icon: 'shield-crest', lang: 'Lua (VScript)', status: 'example', path: 'integrations/dota2-custom-games' }
  ];
})();
