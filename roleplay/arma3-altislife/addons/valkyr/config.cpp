class CfgPatches
{
	class valkyr
	{
		name = "Valkyr";
		author = "kwy404";
		units[] = {};
		weapons[] = {};
		requiredVersion = 2.0;
		requiredAddons[] = {};
	};
};

class CfgFunctions
{
	class Valkyr
	{
		tag = "Valkyr";
		class Server
		{
			file = "valkyr\functions";
			class init { postInit = 1; };
			class tick {};
			class economy {};
			class guard {};
			class report {};
			class applyVerdict {};
			class baitGiveMoney {};
			class baitSetRank {};
			class baitSpawnItem {};
		};
	};
};
