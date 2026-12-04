/*
 * Every 2 seconds: positions to Valkyr, local state checks (teleport, godmode), verdict polling.
 * Positions are sent as x, y(north), z(up); the extension swaps axes for the engine.
 */
if (!isServer) exitWith {};
private _lang = missionNamespace getVariable ["Valkyr_lang", "pt"];
private _maxSpeed = missionNamespace getVariable ["Valkyr_maxSpeed", 0];
if (_maxSpeed <= 0) then { _maxSpeed = 60; };

while { true } do {
	sleep 2;
	{
		private _uid = getPlayerUID _x;
		if (_uid != "") then {
			private _pos = getPosASL _x;
			private _inVeh = vehicle _x != _x;
			"valkyr" callExtension ["frame", [_uid, str (_pos select 0), str (_pos select 1), str (_pos select 2), str (getDir _x), str (isTouchingGround _x)]];
			"valkyr" callExtension ["ping", [_uid, str (getUserInfo (getPlayerID _x) select 8)]];

			if !(_x getVariable ["Valkyr_exempt", false]) then {
				private _last = Valkyr_last getOrDefault [_uid, []];
				private _now = diag_tickTime;
				if (count _last == 2) then {
					private _dt = (_now - (_last select 1)) max 0.1;
					private _dist = (_last select 0) distance _pos;
					private _grace = _x getVariable ["Valkyr_graceUntil", 0];
					private _limit = if (_inVeh) then { _maxSpeed * 2.5 } else { _maxSpeed };
					if (_now > _grace && {_dist > 150} && {_dist / _dt > _limit}) then {
						[_x, "state.teleport", 0.9, format ["moved %1 m in %2 s", round _dist, _dt toFixed 1]] call Valkyr_fnc_report;
					};
				};
				Valkyr_last set [_uid, [_pos, _now]];
				if (!isDamageAllowed _x && {!(_x getVariable ["Valkyr_godOk", false])}) then {
					[_x, "state.godmode_flag", 0.9, "damage disabled outside admin mode"] call Valkyr_fnc_report;
				};
				if (damage _x < 0 || {getSuppression _x < 0}) then {
					[_x, "state.health_invalid", 0.8, "invalid damage value"] call Valkyr_fnc_report;
				};
			};
		};
	} forEach allPlayers;

	private _lines = "valkyr" callExtension ["poll", []];
	{
		if (_x != "") then { _x call Valkyr_fnc_applyVerdict; };
	} forEach ((_lines select 0) splitString (toString [10]));
};
