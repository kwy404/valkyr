// Include this in your gamemode (after a_samp/open.mp) so money, weapons and dialogs your scripts
// create reach the Valkyr filterscript. Pawn keeps the original natives callable inside the stocks.
#if defined _valkyr_hooks_included
	#endinput
#endif
#define _valkyr_hooks_included

stock Vk_GivePlayerMoney(playerid, money)
{
	new r = GivePlayerMoney(playerid, money);
	CallRemoteFunction("Vk_Economy", "isii", playerid, "cash", money, GetPlayerMoney(playerid));
	return r;
}
#if defined _ALS_GivePlayerMoney
	#undef GivePlayerMoney
#else
	#define _ALS_GivePlayerMoney
#endif
#define GivePlayerMoney Vk_GivePlayerMoney

stock Vk_GivePlayerWeapon(playerid, WEAPON:weaponid, ammo)
{
	CallRemoteFunction("Vk_GaveWeapon", "ii", playerid, _:weaponid);
	return GivePlayerWeapon(playerid, weaponid, ammo);
}
#if defined _ALS_GivePlayerWeapon
	#undef GivePlayerWeapon
#else
	#define _ALS_GivePlayerWeapon
#endif
#define GivePlayerWeapon Vk_GivePlayerWeapon

stock Vk_SetPlayerPos(playerid, Float:x, Float:y, Float:z)
{
	CallRemoteFunction("Vk_Authorize", "ii", playerid, 3000);
	return SetPlayerPos(playerid, x, y, z);
}
#if defined _ALS_SetPlayerPos
	#undef SetPlayerPos
#else
	#define _ALS_SetPlayerPos
#endif
#define SetPlayerPos Vk_SetPlayerPos

stock Vk_ShowPlayerDialog(playerid, dialogid, DIALOG_STYLE:style, const caption[], const info[], const button1[], const button2[])
{
	CallRemoteFunction("Vk_DialogShown", "ii", playerid, dialogid);
	return ShowPlayerDialog(playerid, dialogid, style, caption, info, button1, button2);
}
#if defined _ALS_ShowPlayerDialog
	#undef ShowPlayerDialog
#else
	#define _ALS_ShowPlayerDialog
#endif
#define ShowPlayerDialog Vk_ShowPlayerDialog
