class CfgPatches
{
	class ValkyrRP
	{
		units[] = {};
		weapons[] = {};
		requiredVersion = 0.1;
		requiredAddons[] = {"DZ_Data", "DZ_Scripts"};
	};
};

class CfgMods
{
	class ValkyrRP
	{
		dir = "ValkyrRP";
		name = "Valkyr RP";
		author = "kwy404";
		type = "mod";
		dependencies[] = {"Game", "World", "Mission"};
		class defs
		{
			class gameScriptModule { value = ""; files[] = {"ValkyrRP/scripts/3_Game"}; };
			class worldScriptModule { value = ""; files[] = {"ValkyrRP/scripts/4_World"}; };
			class missionScriptModule { value = ""; files[] = {"ValkyrRP/scripts/5_Mission"}; };
		};
	};
};
