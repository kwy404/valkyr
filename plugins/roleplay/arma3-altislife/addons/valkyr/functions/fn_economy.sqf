/*
 * [unit, account, delta, balance, reason] call Valkyr_fnc_economy
 * Call from the server code that changes money (Altis Life: TON_fnc_* handlers that write cash, bank, gang funds).
 * Checks one payment and a rolling minute against the caps in ValkyrCfg and streams the change.
 */
params ["_unit", "_account", "_delta", "_balance", ["_reason", ""]];
if (!isServer) exitWith {};
private _uid = getPlayerUID _unit;
"valkyr" callExtension ["economy", [_uid, _account, str _delta, str _balance, _reason]];
if (_delta <= 0) exitWith {};
private _cfg = missionConfigFile >> "ValkyrCfg";
private _perEvent = getNumber (_cfg >> "maxGainPerEvent"); if (_perEvent <= 0) then { _perEvent = 25000 };
private _perMin = getNumber (_cfg >> "maxGainPerMinute"); if (_perMin <= 0) then { _perMin = 80000 };
if (_delta > _perEvent) then { [_unit, "economy.gain_event", 0.9, format ["%1 +%2 (%3)", _account, _delta, _reason]] call Valkyr_fnc_report; };
private _key = format ["%1:%2", _uid, _account];
private _w = (Valkyr_hits getOrDefault [_key, []]) select { diag_tickTime - (_x select 0) < 60 };
_w pushBack [diag_tickTime, _delta];
Valkyr_hits set [_key, _w];
private _sum = 0; { _sum = _sum + (_x select 1) } forEach _w;
if (_sum > _perMin) then {
	[_unit, "economy.gain_minute", 0.9, format ["%1 +%2 in a minute", _account, _sum]] call Valkyr_fnc_report;
	Valkyr_hits set [_key, []];
};
