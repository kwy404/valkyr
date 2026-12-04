/*
 * Valkyr server init (postInit). Runs on the server only.
 * Settings come from the mission: description.ext, class ValkyrCfg (see mission/description_ext.txt).
 */
if (!isServer) exitWith {};

private _cfg = missionConfigFile >> "ValkyrCfg";
if (!isClass _cfg) exitWith { diag_log "[valkyr] ValkyrCfg missing in description.ext, integration disabled"; };

missionNamespace setVariable ["Valkyr_enforce", getNumber (_cfg >> "enforce") == 1];
missionNamespace setVariable ["Valkyr_allowBan", getNumber (_cfg >> "allowBan") == 1];
missionNamespace setVariable ["Valkyr_localEnforce", getNumber (_cfg >> "localEnforce") == 1];
missionNamespace setVariable ["Valkyr_lang", getText (_cfg >> "lang")];
missionNamespace setVariable ["Valkyr_maxSpeed", getNumber (_cfg >> "maxSpeed")];
missionNamespace setVariable ["Valkyr_rules", createHashMap];
missionNamespace setVariable ["Valkyr_hits", createHashMap];
missionNamespace setVariable ["Valkyr_last", createHashMap];

private _r = "valkyr" callExtension ["init", [
	getText (_cfg >> "baseUrl"), getText (_cfg >> "apiKey"), getText (_cfg >> "signingSecret"),
	getText (_cfg >> "matchId"), getText (_cfg >> "minAction")
]];
diag_log format ["[valkyr] extension init: %1", _r];

addMissionEventHandler ["PlayerConnected", {
	params ["_id", "_uid", "_name", "_jip", "_owner"];
	"valkyr" callExtension ["spawn", [_uid, "0", "0", "0", "0"]];
}];

addMissionEventHandler ["EntityKilled", {
	params ["_victim", "_killer", "_instigator"];
	private _k = if (isNull _instigator) then { _killer } else { _instigator };
	if (isPlayer _victim) then { "valkyr" callExtension ["counter", [getPlayerUID _victim, "deaths", ""]]; };
	if (isPlayer _k && {_k != _victim}) then { "valkyr" callExtension ["counter", [getPlayerUID _k, "kills", ""]]; };
}];

[] spawn Valkyr_fnc_tick;
diag_log "[valkyr] started";
