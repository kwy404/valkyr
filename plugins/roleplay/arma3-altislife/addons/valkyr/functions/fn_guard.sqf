/*
 * Validate a remoteExec call inside a server function:
 *   if !(["life_fnc_buy", [_item, _count], [["STRING", 32], ["SCALAR", 1, 20]], [3, 2]] call Valkyr_fnc_guard) exitWith {};
 * Args: function name, the received arguments, a schema per argument [type, min or max length, max], and
 * [max calls, per seconds]. The caller is found with remoteExecutedOwner. Returns true when the call is valid.
 */
params ["_fn", "_args", "_schema", ["_rate", [5, 5]]];
private _owner = remoteExecutedOwner;
private _caller = (allPlayers select { owner _x == _owner }) param [0, objNull];
if (isNull _caller) exitWith { true };
private _bad = "";
if (count _args > count _schema) then { _bad = "too many arguments"; };
{
	if (_bad == "" && {_forEachIndex < count _args}) then {
		private _v = _args select _forEachIndex;
		_x params ["_type", ["_a", 0], ["_b", 0]];
		if (typeName _v != _type) then { _bad = format ["arg%1 is %2", _forEachIndex + 1, typeName _v]; }
		else {
			if (_type == "SCALAR") then {
				if (!finite _v) then { _bad = format ["arg%1 not finite", _forEachIndex + 1]; }
				else { if (_v < _a || {_v > _b}) then { _bad = format ["arg%1 out of range", _forEachIndex + 1]; }; };
			};
			if (_type == "STRING" && {count _v > _a}) then { _bad = format ["arg%1 too long", _forEachIndex + 1]; };
		};
	};
} forEach _schema;
if (_bad == "") then {
	private _key = format ["%1:%2", getPlayerUID _caller, _fn];
	private _w = (Valkyr_hits getOrDefault [_key, []]) select { diag_tickTime - _x < (_rate select 1) };
	_w pushBack diag_tickTime;
	Valkyr_hits set [_key, _w];
	if (count _w > (_rate select 0)) then { _bad = "rate limit"; };
};
if (_bad != "") then {
	[_caller, "firewall.blocked_call", 0.7, format ["%1: %2", _fn, _bad]] call Valkyr_fnc_report;
	false
} else { true };
