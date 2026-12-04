/* [unit, rule, severity, detail] call Valkyr_fnc_report: log, tell admins, stream to Valkyr, local action. */
params ["_unit", "_rule", "_sev", "_detail"];
if (!isServer || {isNull _unit}) exitWith {};
private _uid = getPlayerUID _unit;
diag_log format ["[valkyr] %1 %2 %3 %4", name _unit, _rule, _sev, _detail];
"valkyr" callExtension ["signal", [_uid, format ["rp:%1", _rule]]];
if (_sev >= 0.7) then {
	private _msg = format ["[Valkyr] %1 (%2): %3", name _unit, _rule, _detail];
	{ if (admin owner _x > 0) then { [_msg] remoteExec ["systemChat", _x]; }; } forEach allPlayers;
};
if (Valkyr_localEnforce && {_sev >= 0.9} && {!(_unit getVariable ["Valkyr_exempt", false])}) then {
	serverCommand format ["#kick %1", getUserInfo (getPlayerID _unit) select 0];
};
