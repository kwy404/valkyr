/* Input: one line from the extension, "uid|action|reason". Applies it when Valkyr_enforce is on. */
private _p = _this splitString "|";
if (count _p < 2) exitWith {};
private _uid = _p select 0;
private _action = _p select 1;
private _reason = if (count _p > 2) then { _p select 2 } else { "" };
private _unit = (allPlayers select { getPlayerUID _x == _uid }) param [0, objNull];
diag_log format ["[valkyr] verdict %1 for %2: %3", _action, _uid, _reason];
if (isNull _unit) exitWith {};
{ if (admin owner _x > 0) then { [format ["[Valkyr] %1: %2 (%3)", name _unit, _action, _reason]] remoteExec ["systemChat", _x]; }; } forEach allPlayers;
if !(missionNamespace getVariable ["Valkyr_enforce", false]) exitWith {};
private _pid = getUserInfo (getPlayerID _unit) select 0;
switch (_action) do {
	case "kick": { serverCommand format ["#kick %1", _pid]; };
	case "restrict": { serverCommand format ["#kick %1", _pid]; };
	case "shadow_queue": { _unit setVariable ["Valkyr_shadow", true, true]; };
	case "ban": {
		if (missionNamespace getVariable ["Valkyr_allowBan", false]) then { serverCommand format ["#exec ban %1", _pid]; } else { serverCommand format ["#kick %1", _pid]; };
	};
};
