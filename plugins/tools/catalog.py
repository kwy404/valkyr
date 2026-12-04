# -*- coding: utf-8 -*-
"""Generates art, per integration READMEs (en, pt, es, ja), COMPATIBILITY.md, the top level README files,
docs/your-own-game.*.md and docs/integrations-site.json from tools/catalog_data.py.
Run from the repository root: python tools/catalog.py   (use --check in CI to detect stale output)."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import catalog_art as art  # noqa: E402
from catalog_data import ENTRIES, NAMING, NOT_BUILT, OWN  # noqa: E402
from catalog_i18n import (CREDIT, ACTIONS, EVENTS, LANG_NAMES, LANGS, LIMITS, OPT_RP, OPT_SDK, PROBLEM, README_NAME, SECTIONS, STATUS,  # noqa: E402
                          STEP, T)

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
CHECK = "--check" in sys.argv
STALE = []

CATS = {
    "engine": T("Game engines", "Engines de jogo", "Motores de juego", "ゲームエンジン"),
    "sdk": T("SDKs", "SDKs", "SDKs", "SDK"),
    "source": T("Source, GoldSrc and classic shooters", "Source, GoldSrc e atiradores clássicos", "Source, GoldSrc y shooters clásicos", "Source/GoldSrcとクラシックシューター"),
    "minecraft": T("Minecraft Java and Bedrock", "Minecraft Java e Bedrock", "Minecraft Java y Bedrock", "Minecraft Java/Bedrock"),
    "survival": T("Survival games", "Jogos de sobrevivência", "Juegos de supervivencia", "サバイバルゲーム"),
    "roleplay": T("Roleplay", "Roleplay", "Roleplay", "ロールプレイ"),
    "league": T("Leagues and tournaments", "Ligas e torneios", "Ligas y torneos", "リーグと大会"),
    "custom": T("Your own game", "Seu próprio jogo", "Tu propio juego", "自作ゲーム"),
}
CAT_SUB = {
    "engine": "Engines", "sdk": "SDKs", "source": "Source and classic", "minecraft": "Minecraft",
    "survival": "Survival", "roleplay": "Roleplay", "league": "Leagues", "custom": "Your own game",
}

SUBSET = {
    "amxx": ["base_url", "api_key", "match_id", "frame_hz", "min_action", "enforce", "allow_ban"],
    "pocketmine": ["base_url", "api_key", "signing_secret", "match_id", "frame_hz", "batch_size", "max_queue", "min_action", "enforce", "allow_ban"],
    "endstone": ["base_url", "api_key", "signing_secret", "match_id", "frame_hz", "min_action", "enforce", "allow_ban", "restrict_minutes"],
    "godot": ["base_url", "api_key", "signing_secret", "match_id", "frame_hz", "min_action", "enforce"],
    "unreal": ["base_url", "api_key", "signing_secret", "match_id", "frame_hz", "batch_size", "min_action", "enforce"],
    "sourcemod": ["base_url", "api_key", "signing_secret", "match_id", "frame_hz", "batch_size", "min_action", "enforce", "allow_ban", "restrict_minutes"],
}

EXTRA_OPTS = {
    "valkyr-store": [
        ("url", "(none)", "Connection string: mysql://, mariadb://, postgres://, sqlite:path or an oxmysql style string. Empty means memory only.", "String de conexão: mysql://, mariadb://, postgres://, sqlite:caminho ou no estilo do oxmysql. Vazio significa só memória.", "Cadena de conexión: mysql://, mariadb://, postgres://, sqlite:ruta o estilo oxmysql. Vacío significa solo memoria.", "接続文字列: mysql://、mariadb://、postgres://、sqlite:パス、またはoxmysql形式。空ならメモリのみ。"),
        ("adapter", "(none)", "A Kastor adapter you built yourself. Wins over url.", "Um adaptador Kastor criado por você. Tem prioridade sobre url.", "Un adaptador Kastor creado por ti. Tiene prioridad sobre url.", "自作のKastorアダプター。urlより優先。"),
        ("migrate", "true", "Apply the packaged SQL migrations at start.", "Aplica as migrations SQL do pacote ao iniciar.", "Aplica las migraciones SQL del paquete al iniciar.", "起動時に同梱のSQLマイグレーションを適用。"),
        ("maxQueueRows", "2000", "Cap of queued batches, oldest dropped first.", "Limite de lotes na fila, os mais antigos caem primeiro.", "Límite de lotes en cola, los más antiguos se descartan primero.", "キューのバッチ上限。古いものから破棄。"),
        ("queueTtlMs", "600000", "Queued batches older than this are discarded instead of replayed.", "Lotes mais velhos que isso são descartados em vez de reenviados.", "Los lotes más antiguos que esto se descartan en lugar de reenviarse.", "これより古いバッチは再送せず破棄。"),
    ],
    "fivem-rp-store": [
        ("valkyr_store_url", "(mysql_connection_string)", "Connection string for the store. When empty the oxmysql convar mysql_connection_string is used, in either of its two formats.", "String de conexão do store. Vazia, usa a convar mysql_connection_string do oxmysql, nos dois formatos.", "Cadena de conexión del store. Vacía, usa la convar mysql_connection_string de oxmysql, en sus dos formatos.", "ストアの接続文字列。空ならoxmysqlのConVar mysql_connection_string（どちらの形式も可）を使用。"),
        ("exports", "AddBan, PeekBan, ActiveBan, RemoveBan, SaveTrust, GetTrust, QueuePush, QueueTake, QueueDone", "Server exports of valkyr-store. fivem-rp calls them when the resource is started and ignores them otherwise.", "Exports de servidor do valkyr-store. O fivem-rp os chama quando o resource está iniciado e os ignora caso contrário.", "Exports de servidor de valkyr-store. fivem-rp los llama cuando el recurso está iniciado y los ignora en caso contrario.", "valkyr-storeのサーバーエクスポート。リソースが起動中ならfivem-rpが呼び出し、なければ無視します。"),
    ],
    "league-webhook": [
        ("listen.host / listen.port", "127.0.0.1 / 7430", "Where the adapter listens. Put a TLS proxy in front when match servers are remote.", "Onde o adaptador escuta. Coloque um proxy TLS na frente se os servidores de partida forem remotos.", "Dónde escucha el adaptador. Pon un proxy TLS delante si los servidores de partida son remotos.", "アダプターの待ち受け先。試合サーバーがリモートならTLSプロキシを置きます。"),
        ("valkyr.*", "see table above", "Connection options (base_url, api_key, signing_secret, min_action, enforce, frame_hz).", "Opções de conexão (base_url, api_key, signing_secret, min_action, enforce, frame_hz).", "Opciones de conexión (base_url, api_key, signing_secret, min_action, enforce, frame_hz).", "接続オプション（base_url, api_key, signing_secret, min_action, enforce, frame_hz）。"),
        ("hook_secret", "(empty)", "When set, every POST to /hook/<matchId> must carry X-League-Signature: t=<ms>,v1=<hmac>, built like Valkyr-Signature.", "Se definido, todo POST em /hook/<matchId> precisa de X-League-Signature: t=<ms>,v1=<hmac>, montado como o Valkyr-Signature.", "Si se define, todo POST a /hook/<matchId> debe llevar X-League-Signature: t=<ms>,v1=<hmac>, construido como Valkyr-Signature.", "設定すると /hook/<matchId> へのPOSTにValkyr-Signatureと同じ方式の X-League-Signature が必要。"),
        ("actions_webhook", "(empty)", "Your match server admin endpoint. Receives {match, player, action, reason, enforce} for kick, restrict and ban.", "Endpoint admin do seu servidor de partidas. Recebe {match, player, action, reason, enforce} para kick, restrict e ban.", "Endpoint admin de tu servidor de partidas. Recibe {match, player, action, reason, enforce} para kick, restrict y ban.", "試合サーバーの管理エンドポイント。kick/restrict/banで {match, player, action, reason, enforce} を受信。"),
        ("discord_webhook / locale", "(empty) / pt", "Discord alerts for verdicts, roster violations and match end. Languages: pt, en, es, ja.", "Alertas no Discord para vereditos, violações de lista e fim de partida. Idiomas: pt, en, es, ja.", "Alertas en Discord para veredictos, violaciones de lista y fin de partida. Idiomas: pt, en, es, ja.", "判定、ロースター違反、試合終了のDiscord通知。言語: pt, en, es, ja。"),
        ("tournament.enabled / rosters / lock_roster / forfeit_on_ban", "false", "Tournament mode: per match player lists (alert when someone else joins), and optional forfeit tracking after a ban verdict.", "Modo torneio: listas de jogadores por partida (alerta quando outro entra) e controle opcional de W.O. após veredito de ban.", "Modo torneo: listas de jugadores por partida (alerta cuando entra otro) y seguimiento opcional de derrota por incomparecencia tras un veredicto de ban.", "大会モード: 試合ごとの選手リスト（別人が参加すると通知）、BAN判定後の不戦敗追跡（任意）。"),
    ],
    "quake3": [
        ("preset", "quake3", "Built-in rules and RCON style: quake3 or ark. You can also give your own `rules` list of {regex, type} entries.", "Regras e estilo de RCON embutidos: quake3 ou ark. Você também pode dar sua própria lista `rules` de {regex, type}.", "Reglas y estilo de RCON incluidos: quake3 o ark. También puedes dar tu propia lista `rules` de {regex, type}.", "組み込みルールとRCON方式: quake3 または ark。独自の `rules`（{regex, type}）も指定できます。"),
        ("log_file", "(required)", "The server log to follow (games.log for ioquake3).", "O log do servidor a seguir (games.log no ioquake3).", "El log del servidor a seguir (games.log en ioquake3).", "追跡するサーバーログ（ioquake3ではgames.log）。"),
        ("rcon.host / port / password / kind", "127.0.0.1 / 27960 / - / from preset", "Where verdicts are applied: quake (UDP) or source (TCP) RCON. Command templates: `kick`, `ban`.", "Onde os vereditos são aplicados: RCON quake (UDP) ou source (TCP). Modelos de comando: `kick`, `ban`.", "Dónde se aplican los veredictos: RCON quake (UDP) o source (TCP). Plantillas de comando: `kick`, `ban`.", "判定の適用先: quake（UDP）またはsource（TCP）RCON。コマンドテンプレート `kick`, `ban`。"),
        ("valkyr.*", "see example", "base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban.", "base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban.", "base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban.", "base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban。"),
    ],
    "palworld": [
        ("palworld.host / port", "127.0.0.1 / 8212", "The REST API of the dedicated server (RESTAPIPort in PalWorldSettings.ini). Keep it off the public internet.", "A API REST do servidor dedicado (RESTAPIPort em PalWorldSettings.ini). Mantenha fora da internet pública.", "La API REST del servidor dedicado (RESTAPIPort en PalWorldSettings.ini). Manténla fuera de internet público.", "専用サーバーのREST API（PalWorldSettings.iniのRESTAPIPort）。公開インターネットに出さないでください。"),
        ("palworld.admin_password", "(required)", "The AdminPassword of the server (HTTP basic auth, user admin).", "O AdminPassword do servidor (HTTP basic auth, usuário admin).", "El AdminPassword del servidor (HTTP basic auth, usuario admin).", "サーバーのAdminPassword（HTTP Basic認証、ユーザーadmin）。"),
        ("poll_seconds", "1", "Seconds between player list polls.", "Segundos entre consultas da lista de jogadores.", "Segundos entre consultas de la lista de jugadores.", "プレイヤーリストを取得する間隔（秒）。"),
        ("valkyr.*", "see example", "base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban.", "base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban.", "base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban.", "base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban。"),
    ],
}
EXTRA_OPTS["ark"] = EXTRA_OPTS["quake3"]


def rel_root(path):
    return "/".join([".."] * len([p for p in path.replace("\\", "/").split("/") if p]))


def put(path, text):
    full = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    old = None
    if os.path.exists(full):
        with open(full, "rb") as f:
            old = f.read()
    data = text.replace("\r\n", "\n").encode("utf-8")
    if old != data:
        STALE.append(path)
        if not CHECK:
            with open(full, "wb") as f:
                f.write(data)


def opts_for(e):
    if e["id"] in EXTRA_OPTS:
        base = [o for o in OPT_SDK if o[0] in ("base_url", "api_key", "signing_secret", "match_id", "min_action", "enforce", "allow_ban")] if e["id"] != "league-webhook" else []
        return EXTRA_OPTS[e["id"]] if not base else EXTRA_OPTS[e["id"]]
    if e["opts"] == "rp":
        return list(OPT_SDK) + list(OPT_RP)
    if e["id"] in SUBSET:
        return [o for o in OPT_SDK if o[0] in SUBSET[e["id"]]]
    if e["id"] == "amxx":
        return [o for o in OPT_SDK if o[0] in SUBSET["amxx"]]
    return list(OPT_SDK)


def sub(text, **kw):
    for k, v in kw.items():
        text = text.replace("{" + k + "}", v)
    return text


FRAG = {
    "pt": [(" or later", " ou superior"), (" to build", " para compilar"), (" (optional)", " (opcional)"), (" enabled", " ativado")],
    "es": [(" or later", " o posterior"), (" to build", " para compilar"), (" (optional)", " (opcional)"), (" enabled", " activado")],
    "ja": [(" or later", " 以降"), (" to build", " （ビルド用）"), (" (optional)", "（任意）"), (" enabled", " 有効")],
}


def loc(text, lang):
    for a, b in FRAG.get(lang, []):
        text = text.replace(a, b)
    return text


def guide(e, lang):
    """Complete install and configure guide for one language as plain data."""
    fmt = dict(dir=e["dir"], build=e["build"], artifact=loc(e["artifact"], lang).replace("`", "'"), dest=loc(e["dest"], lang).replace("`", "'"), cfg=e["cfg"], id=e["id"], game=e["game"], base_url="<base_url>")
    if e["main"]:
        download = [sub(STEP["more_main"][lang], **fmt)]
        install, verify = [], []
    else:
        download = [sub(STEP["get" if e["build"] else "get_nobuild"][lang], **fmt)]
        install = [sub(STEP["copy"][lang], **fmt), sub(STEP["start"][lang], **fmt), sub(STEP["edit"][lang], **fmt), sub(STEP["restart"][lang], **fmt)]
        verify = [sub(STEP[k][lang], **fmt) for k in ("v1", "v2", "v3")]
    prereq = [STEP["req_base"][lang]] + [loc(r, lang) for r in e["req"]]
    keys = ["no_data", "unauthorized", "no_action", "ban_kick", "load", "cost"]
    if e["id"] not in ("amxx", "pocketmine"):
        keys.insert(2, "clock")
    problems = [{"problem": PROBLEM[k][{"en": 0, "pt": 1, "es": 2, "ja": 3}[lang]], "fix": PROBLEM[k][{"en": 4, "pt": 5, "es": 6, "ja": 7}[lang]]} for k in keys]
    options = []
    li = {"en": 2, "pt": 3, "es": 4, "ja": 5}[lang]
    for o in opts_for(e):
        options.append({"key": o[0], "default": o[1], "meaning": o[li]})
    naming = NAMING.get(e["naming"])
    limits = [LIMITS[k][lang] for k in e["limits"]]
    if e["opts"] == "rp" or e["cat"] in ("minecraft", "survival", "source", "engine"):
        limits = [SECTIONS["server_only"][lang]] + limits
    return {"prerequisites": prereq, "download": download, "install": install,
            "configure": {"file": e["cfg"], "naming": naming[lang] if naming else "", "options": options},
            "verify": verify, "problems": problems, "limits": limits}


def img(rel, name, size=20, kind="icons"):
    return '<img src="%s/docs/art/%s/%s.svg" width="%d" height="%d" alt="">' % (rel, kind, name, size, size)


def readme(e, lang, others):
    rel = rel_root(e["dir"])
    g = guide(e, lang)
    L = lambda k: SECTIONS[k][lang]  # noqa: E731
    out = []
    out.append('<p align="center"><img src="%s/docs/art/headers/%s.svg" alt="%s" width="100%%"></p>\n' % (rel, e["id"], e["game"]))
    out.append("# Valkyr: %s\n" % e["game"])
    out.append(" | ".join(("**%s**" % LANG_NAMES[l]) if l == lang else "[%s](%s)" % (LANG_NAMES[l], README_NAME[l]) for l in LANGS) + "\n")
    out.append("%s\n" % e["summary"][lang])
    out.append("%s %s: %s  \n%s %s: %s  \n%s %s: **%s**\n" % (img(rel, "platform-" + e["plat"]), STEP["method"][lang], e["method"], img(rel, "cat-" + e["cat"]), STEP["category"][lang], CATS[e["cat"]][lang], img(rel, "step-verify"), L("status"), STATUS[e["status"]][lang]))
    if e["credit"]:
        out.append("## %s" % L("credit"))
        out.append(CREDIT[lang] + chr(10))
    if e["tags"]:
        out.append("%s: %s\n" % (STEP["tags"][lang], ", ".join("`%s`" % t for t in e["tags"])))
    if others:
        out.append("Also: " + ", ".join(o["game"] for o in others) + ".\n")
    out.append("## %s %s\n" % (img(rel, "step-download"), L("how")))
    out.append("1. %s %s\n2. %s %s\n3. %s %s\n4. %s %s\n" % (img(rel, "step-download"), "`" + e["dir"] + "`", img(rel, "step-install"), "`" + e["dest"] + "`", img(rel, "step-config"), "`" + e["cfg"] + "`", img(rel, "step-verify"), "`[Valkyr]`") if not e["main"] else "")
    out.append("## %s\n\n%s\n" % (L("req"), "\n".join("- " + p for p in g["prerequisites"])))
    out.append("## %s\n\n%s\n" % (L("install"), "\n".join("%d. %s" % (i + 1, s) for i, s in enumerate(g["download"] + g["install"]))))
    if not e["main"]:
        out.append("## %s\n\n`%s`\n" % (L("configure"), g["configure"]["file"]))
        if g["configure"]["naming"]:
            out.append(g["configure"]["naming"] + "\n")
        out.append("| %s | %s | %s |\n|---|---|---|\n%s\n" % (L("option"), L("default"), L("meaning"), "\n".join("| `%s` | `%s` | %s |" % (o["key"], o["default"], o["meaning"]) for o in g["configure"]["options"])))
    out.append("## %s\n\n%s\n" % (L("events"), "\n".join("- %s %s" % (img(rel, "event-" + k), EVENTS[k][lang]) for k in e["events"] if k in EVENTS)))
    out.append("## %s\n\n%s\n" % (L("actions"), "\n".join("- %s `%s`: %s" % (img(rel, "action-" + k), k, ACTIONS[k][lang]) for k in e["actions"])))
    if g["verify"]:
        out.append("## %s\n\n%s\n" % (L("verify"), "\n".join("%d. %s" % (i + 1, s) for i, s in enumerate(g["verify"]))))
        out.append("## %s\n\n%s\n" % (L("problems"), "\n".join("- **%s** %s" % (p["problem"], p["fix"]) for p in g["problems"])))
    out.append("## %s\n\n%s\n" % (L("limits"), "\n".join("- " + s for s in g["limits"]) or "-"))
    out.append("## %s\n\n%s %s\n" % (L("status"), img(rel, "step-verify"), STATUS[e["status"]][lang]))
    return "\n".join(x for x in out if x != "")


def site_entry(e):
    gd = {l: guide(e, l) for l in LANGS}
    steps = {l: gd[l]["download"] + gd[l]["install"] for l in LANGS}
    return {
        "id": e["id"], "game": e["game"], "category": e["cat"], "tags": e["tags"], "method": e["method"], "platform": e["plat"],
        "events": e["events"], "actions": e["actions"], "status": e["status"], "in_main_repository": e["main"], "path": e["dir"],
        "summary": e["summary"], "illustration": "docs/art/headers/%s.svg" % e["id"],
        "icons": {"platform": "docs/art/icons/platform-%s.svg" % e["plat"], "category": "docs/art/icons/cat-%s.svg" % e["cat"]},
        "install_steps": steps, "guide": gd,
        **({"credits": [{"name": "Kastor", "package": "kastor-orm", "version": "0.2.0", "url": "https://github.com/kwy404/kastor", "author": "kwy404", "optional": True, "note": CREDIT}]} if e["credit"] else {}),
    }


def own_guides():
    out = []
    for o in OWN:
        out.append({"id": o["id"], "name": o["name"], "category": o["cat"], "package": o["pkg"], "language": o["lang"], "platform": o["plat"],
                    "illustration": "docs/art/headers/own-%s.svg" % o["id"], "install": o["install"], "minimal_event_integration": o["minimal"], "act_on_verdicts": o["verdict"]})
    return out


OWN_TEXT = {
    "title": T("Your own game", "Seu próprio jogo", "Tu propio juego", "自作ゲーム"),
    "intro": T("Pick the engine or SDK that matches your server. Each guide shows how to install it, send the minimal events and act on verdicts. Every guide is server side only.",
               "Escolha a engine ou SDK do seu servidor. Cada guia mostra como instalar, enviar os eventos mínimos e agir sobre vereditos. Todos os guias são somente server side.",
               "Elige el motor o SDK de tu servidor. Cada guía muestra cómo instalarlo, enviar los eventos mínimos y actuar sobre los veredictos. Todas las guías son solo server side.",
               "サーバーに合うエンジンまたはSDKを選びます。各ガイドはインストール、最小イベントの送信、判定への対応を示します。すべてサーバー側のみです。"),
    "minimal": T("Minimal event integration", "Integração mínima de eventos", "Integración mínima de eventos", "最小のイベント連携"),
    "verdicts": T("Acting on verdicts", "Agindo sobre vereditos", "Actuando sobre veredictos", "判定への対応"),
    "contract": T("Ids are unsigned 64 bit numbers (Steam ids as they are, otherwise FNV-1a 64 of your account string). The wire format is in docs/PROTOCOL.md.",
                  "Ids são números de 64 bits sem sinal (Steam ids como estão, ou FNV-1a 64 da sua string de conta). O formato está em docs/PROTOCOL.md.",
                  "Los ids son números de 64 bits sin signo (Steam ids tal cual, o FNV-1a 64 de tu cadena de cuenta). El formato está en docs/PROTOCOL.md.",
                  "IDは符号なし64ビット整数（Steam IDはそのまま、それ以外はアカウント文字列のFNV-1a 64）。通信形式は docs/PROTOCOL.md。"),
}


def own_page(lang):
    rel = ".."
    out = ['<p align="center"><img src="art/headers/own-game.svg" alt="" width="100%"></p>\n', "# %s\n" % OWN_TEXT["title"][lang],
           " | ".join(("**%s**" % LANG_NAMES[l]) if l == lang else "[%s](your-own-game.%s.md)" % (LANG_NAMES[l], l) for l in LANGS) + "\n",
           OWN_TEXT["intro"][lang] + "\n", OWN_TEXT["contract"][lang] + "\n"]
    for o in OWN:
        out.append("## %s %s\n" % (img(rel, "platform-" + o["plat"]).replace("../docs/art", "art"), o["name"]))
        out.append("%s `%s`\n" % (img(rel, "step-install").replace("../docs/art", "art"), o["pkg"]))
        out.append(o["install"][lang] + "\n")
        out.append("**%s**\n\n```%s\n%s\n```\n" % (OWN_TEXT["minimal"][lang], o["lang"], o["minimal"]))
        out.append("**%s**\n\n```%s\n%s\n```\n" % (OWN_TEXT["verdicts"][lang], o["lang"], o["verdict"]))
    return "\n".join(out)


def compat_md():
    rows = ["| Game | Method | Events | Verdict actions | Status | Limits |", "|---|---|---|---|---|---|"]
    for e in ENTRIES:
        lim = "; ".join(LIMITS[k]["en"].split(":")[0].rstrip(".") if False else LIMITS[k]["en"] for k in e["limits"] if k != "enforce_off") or "none known"
        rows.append("| %s | %s (`%s`) | %s | %s | %s | %s |" % (e["game"], e["method"], e["dir"], ", ".join(e["events"]), ", ".join(e["actions"]), STATUS[e["status"]]["en"], lim))
    nb = "\n".join("- **%s**: %s" % (a, b) for a, b in NOT_BUILT)
    return """# Compatibility

Every integration is server side only: a plugin, mod or script the operator installs, or an official server API.
Nothing here injects into, hooks or reads memory of a game client, and nothing bypasses a game's own anti-cheat or its terms.
Verdict actions are applied through the game's own admin API; `enforce` is off and `allow_ban` is off by default.

## Status legend

- **Tests pass locally**: the integration's own unit tests ran for real (Node, Python, Rust, adapters).
- **Syntax or compile checked locally**: the code was parsed or smoke tested against mocks, but never ran on the real game server.
- **Untested on a real server (CI job configured)**: no compiler or game runtime was available while writing it. The CI workflow compiles what it can; treat the first real run as a test run.
- **Documentation only, not built**.

No integration has been run against a live game server yet. Expect to adjust API names on the first compile for the ones marked untested.

## Matrix

%s

## Considered and not built

%s
""" % ("\n".join(rows), nb)


def top_readme(lang):
    L = lambda k: SECTIONS[k][lang]  # noqa: E731
    out = ['<p align="center"><img src="docs/art/categories/custom.svg" alt="Valkyr integrations" width="100%"></p>\n', "# Valkyr integrations\n",
           " | ".join(("**%s**" % LANG_NAMES[l]) if l == lang else "[%s](%s)" % (LANG_NAMES[l], "README.md" if l == "en" else "README.%s.md" % l) for l in LANGS) + "\n",
           {"en": "Server side game integrations for Valkyr, the open source Rust anti-cheat. Each folder has its own illustrated guide in four languages.",
            "pt": "Integrações server side de jogos para o Valkyr, o anti-cheat open source em Rust. Cada pasta tem seu guia ilustrado em quatro idiomas.",
            "es": "Integraciones server side de juegos para Valkyr, el anti-cheat open source en Rust. Cada carpeta tiene su guía ilustrada en cuatro idiomas.",
            "ja": "オープンソースRust製アンチチートValkyrのサーバー側ゲーム統合。各フォルダーに4言語の図解ガイドがあります。"}[lang] + "\n",
           "[COMPATIBILITY.md](COMPATIBILITY.md) | [docs/PROTOCOL.md](docs/PROTOCOL.md) | [docs/LEAGUES.md](docs/LEAGUES.md) | [%s](docs/your-own-game.%s.md)\n" % (OWN_TEXT["title"][lang], lang)]
    for cat in CATS:
        items = [e for e in ENTRIES if e["cat"] == cat]
        if not items:
            continue
        out.append("## %s %s\n" % (img(".", "cat-" + cat, 22), CATS[cat][lang]))
        for e in items:
            path = e["dir"] if not e["main"] else "../valkyr/" + e["dir"]
            link = "%s/%s" % (e["dir"], README_NAME[lang]) if not e["main"] else path
            out.append("- %s [%s](%s) %s %s" % (img(".", "platform-" + e["plat"], 18), e["game"], link, img(".", "step-verify", 14), STATUS[e["status"]][lang]))
        out.append("")
    out.append("## " + SECTIONS["credit"][lang] + chr(10))
    out.append(CREDIT[lang] + chr(10))
    return "\n".join(out)


def main():
    art.build_icons()
    art.build_categories({c: (CATS[c]["en"], CAT_SUB[c]) for c in CATS})
    for e in ENTRIES:
        chips = [CATS[e["cat"]]["en"], STATUS[e["status"]]["en"].split(" (")[0]] + e["tags"][:2]
        art.write(os.path.join(art.OUT, "headers", e["id"] + ".svg"), art.header_svg(e["game"], e["method"], e["cat"], chips))
    for o in OWN:
        art.write(os.path.join(art.OUT, "headers", "own-%s.svg" % o["id"]), art.header_svg(o["name"], "Your own game", o["cat"], ["Server side", o["pkg"].split("/")[-1]]))
    art.write(os.path.join(art.OUT, "headers", "own-game.svg"), art.header_svg("Your own game", "Unity, Unreal, Godot, Bevy, Roblox, Node, Python, Go, Java, .NET, C ABI", "custom", ["Engines", "SDKs"]))
    seen = {}
    for e in ENTRIES:
        if e["main"] or e["status"] == "doc":
            continue
        seen.setdefault(e["dir"], []).append(e)
    for d, group in seen.items():
        e, others = group[0], group[1:]
        for lang in LANGS:
            put(os.path.join(d, README_NAME[lang]), readme(e, lang, others))
    put("COMPATIBILITY.md", compat_md())
    for lang in LANGS:
        put("README.md" if lang == "en" else "README.%s.md" % lang, top_readme(lang))
        put("docs/your-own-game.%s.md" % lang, own_page(lang))
    site = {
        "schema": 1, "project": "valkyr-integrations",
        "languages": LANGS,
        "categories": [{"id": c, "name": CATS[c], "illustration": "docs/art/categories/%s.svg" % c, "icon": "docs/art/icons/cat-%s.svg" % c} for c in CATS],
        "statuses": {k: v for k, v in STATUS.items()},
        "events": {k: {"label": v, "icon": "docs/art/icons/event-%s.svg" % k} for k, v in EVENTS.items()},
        "actions": {k: {"label": v, "icon": "docs/art/icons/action-%s.svg" % k} for k, v in ACTIONS.items()},
        "credits": [{"name": "Kastor", "package": "kastor-orm", "version": "0.2.0", "url": "https://github.com/kwy404/kastor", "author": "kwy404", "note": CREDIT}],
        "integrations": [site_entry(e) for e in ENTRIES],
        "your_own_game": {"id": "your-own-game", "name": OWN_TEXT["title"], "illustration": "docs/art/headers/own-game.svg",
                          "intro": OWN_TEXT["intro"], "guides": own_guides(), "pages": {l: "docs/your-own-game.%s.md" % l for l in LANGS}},
    }
    put("docs/integrations-site.json", json.dumps(site, ensure_ascii=False, indent=1) + "\n")
    print("stale/updated files:", len(STALE))
    if CHECK and STALE:
        print("\n".join(STALE[:20]))
        sys.exit(1)


if __name__ == "__main__":
    main()
