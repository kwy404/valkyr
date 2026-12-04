/* Honeypot: whitelisted in CfgRemoteExec but called by no honest client. Any call is a cheat menu. */
if (!isServer) exitWith {};
private _caller = (allPlayers select { owner _x == remoteExecutedOwner }) param [0, objNull];
if (!isNull _caller) then { [_caller, "honeypot", 1.0, "baitGiveMoney"] call Valkyr_fnc_report; };
