# -*- coding: utf-8 -*-
"""Phrase tables for the generated documentation. Languages: en, pt, es, ja. Docs only: code stays ASCII."""

LANGS = ["en", "pt", "es", "ja"]
LANG_NAMES = {"en": "English", "pt": "Português", "es": "Español", "ja": "日本語"}
README_NAME = {"en": "README.md", "pt": "README.pt.md", "es": "README.es.md", "ja": "README.ja.md"}


def T(en, pt, es, ja):
    return {"en": en, "pt": pt, "es": es, "ja": ja}


SECTIONS = {
    "how": T("How it works", "Como funciona", "Cómo funciona", "仕組み"),
    "req": T("Requirements", "Requisitos", "Requisitos", "前提条件"),
    "install": T("Install", "Instalação", "Instalación", "インストール"),
    "configure": T("Configure", "Configuração", "Configuración", "設定"),
    "events": T("Events sent to Valkyr", "Eventos enviados ao Valkyr", "Eventos enviados a Valkyr", "Valkyrへ送信するイベント"),
    "actions": T("Verdict actions", "Ações de veredito", "Acciones de veredicto", "判定アクション"),
    "verify": T("Verify it works", "Verificar o funcionamento", "Verificar que funciona", "動作確認"),
    "problems": T("Common problems", "Problemas comuns", "Problemas comunes", "よくある問題"),
    "limits": T("Limits", "Limitações", "Límites", "制限"),
    "status": T("Status", "Status", "Estado", "ステータス"),
    "option": T("Option", "Opção", "Opción", "オプション"),
    "default": T("Default", "Padrão", "Por defecto", "既定値"),
    "meaning": T("Meaning", "Significado", "Significado", "意味"),
    "server_only": T("Server side only: nothing is installed on or read from player machines.",
                     "Somente no servidor: nada é instalado nem lido nas máquinas dos jogadores.",
                     "Solo en el servidor: no se instala ni se lee nada en las máquinas de los jugadores.",
                     "サーバー側のみ。プレイヤーのマシンへのインストールや読み取りはありません。"),
}

STATUS = {
    "tested": T("Tests pass locally", "Testes passam localmente", "Las pruebas pasan en local", "ローカルでテスト成功"),
    "checked": T("Syntax or compile checked locally", "Sintaxe ou compilação verificada localmente", "Sintaxis o compilación verificada en local", "ローカルで構文・コンパイル確認済み"),
    "untested": T("Untested on a real server (CI job configured)", "Não testado em servidor real (job de CI configurado)", "Sin probar en un servidor real (trabajo de CI configurado)", "実サーバーでは未検証（CIジョブ設定済み）"),
    "doc": T("Documentation only, not built", "Somente documentação, não construído", "Solo documentación, no construido", "文書のみ（未実装）"),
}

EVENTS = {
    "join": T("Join and leave with a stable account id", "Entrada e saída com id de conta estável", "Entrada y salida con id de cuenta estable", "安定したアカウントIDでの参加・退出"),
    "move": T("Movement ticks at a capped rate", "Ticks de movimento com taxa limitada", "Ticks de movimiento con tasa limitada", "レート制限付きの移動ティック"),
    "shot": T("Shots, hits and damage", "Tiros, acertos e dano", "Disparos, impactos y daño", "発射・命中・ダメージ"),
    "kill": T("Kills and deaths", "Abates e mortes", "Muertes y bajas", "キルとデス"),
    "economy": T("Economy and inventory changes", "Economia e inventário", "Economía e inventario", "経済とインベントリの変化"),
    "chat": T("Chat volume for spam signals (text never leaves the server)", "Volume de chat para sinais de spam (o texto nunca sai do servidor)", "Volumen de chat para señales de spam (el texto nunca sale del servidor)", "スパム検出用チャット量（本文は送信しません）"),
    "ping": T("Ping and packet loss", "Ping e perda de pacotes", "Ping y pérdida de paquetes", "Pingとパケットロス"),
    "firewall": T("Server event firewall: schemas, rate limits, distance checks, blocked-call log", "Firewall de eventos do servidor: esquemas, limites, distância, log de chamadas bloqueadas", "Firewall de eventos del servidor: esquemas, límites, distancia, registro de llamadas bloqueadas", "サーバーイベントファイアウォール（スキーマ、頻度制限、距離チェック、拒否ログ）"),
    "honeypot": T("Honeypot events that no honest client ever calls", "Eventos isca que nenhum cliente honesto chama", "Eventos señuelo que ningún cliente honesto llama", "正常なクライアントは呼ばないハニーポットイベント"),
    "rp_economy": T("Money, bank, item, job payout and vehicle hooks: dupes, injection, impossible payouts", "Ganchos de dinheiro, banco, itens, pagamentos de emprego e veículos: dupes, injeção, pagamentos impossíveis", "Ganchos de dinero, banco, objetos, pagos de trabajo y vehículos: duplicados, inyección, pagos imposibles", "現金・銀行・アイテム・職業報酬・車両のフック（複製、注入、不可能な報酬）"),
    "state": T("State checks: teleport, noclip, godmode, health and armor, spectate", "Checagens de estado: teleporte, noclip, godmode, vida e colete, espectar", "Comprobaciones de estado: teletransporte, noclip, godmode, vida y chaleco, espectar", "状態チェック（テレポート、ノークリップ、ゴッドモード、体力とアーマー、観戦）"),
    "entities": T("Entity checks: spawn limits, explosions, fire, blacklisted models, weapon not owned", "Checagens de entidades: limites de spawn, explosões, fogo, modelos proibidos, arma não possuída", "Comprobaciones de entidades: límites de spawn, explosiones, fuego, modelos prohibidos, arma no poseída", "エンティティチェック（スポーン上限、爆発、火置、禁止モデル、未所持武器）"),
    "txadmin": T("txAdmin ban and warn mirroring", "Espelhamento de bans e avisos do txAdmin", "Reflejo de bans y avisos de txAdmin", "txAdminのBAN・警告のミラーリング"),
    "discord": T("Discord webhook alerts (Portuguese by default)", "Alertas por webhook do Discord (português por padrão)", "Alertas por webhook de Discord (portugués por defecto)", "Discord Webhook通知（既定はポルトガル語）"),
    "roster": T("Tournament roster and match lifecycle", "Lista de jogadores do torneio e ciclo da partida", "Lista de jugadores del torneo y ciclo de la partida", "大会ロースターと試合ライフサイクル"),
}

ACTIONS = {
    "log": T("log", "registrar", "registrar", "記録"),
    "review": T("flag for review", "marcar para revisão", "marcar para revisión", "レビュー用にフラグ"),
    "shadow_queue": T("shadow queue (tag or move to a separate bucket)", "fila sombra (marcar ou mover para outro bucket)", "cola sombra (marcar o mover a otro bucket)", "シャドウキュー（タグ付けまたは別バケットへ移動）"),
    "kick": T("kick", "expulsar", "expulsar", "キック"),
    "restrict": T("timed ban", "ban temporário", "ban temporal", "期限付きBAN"),
    "ban": T("ban (only when allow_ban is on, otherwise a kick)", "ban (somente com allow_ban ligado, senão expulsa)", "ban (solo con allow_ban activo, si no expulsa)", "BAN（allow_ban有効時のみ、無効ならキック）"),
}

LIMITS = {
    "enforce_off": T("Verdicts are only logged until enforce is switched on (the default is off).", "Vereditos só são registrados até ligar enforce (padrão desligado).", "Los veredictos solo se registran hasta activar enforce (por defecto apagado).", "enforceを有効にするまで判定はログのみ（既定は無効）。"),
    "no_hmac": T("No HMAC primitive on this platform: Valkyr-Signature is not sent. Use a private link or a signing relay.", "Sem primitiva HMAC nesta plataforma: Valkyr-Signature não é enviado. Use rede privada ou um relay que assina.", "Sin primitiva HMAC en esta plataforma: no se envía Valkyr-Signature. Usa una red privada o un relay que firme.", "このプラットフォームにはHMACがないためValkyr-Signatureは送りません。専用回線か署名リレーを使ってください。"),
    "no_aim": T("The server does not expose aim or shot data here: movement, joins and economy only.", "O servidor não expõe mira nem tiros aqui: apenas movimento, entradas e economia.", "El servidor no expone puntería ni disparos aquí: solo movimiento, entradas y economía.", "ここではサーバーがエイムや射撃を公開しないため、移動・参加・経済のみ。"),
    "no_ground": T("The server cannot report ground contact, so hover noclip detection is off.", "O servidor não informa contato com o chão, então a detecção de noclip por flutuação fica desligada.", "El servidor no informa el contacto con el suelo, así que la detección de noclip por flotación está apagada.", "サーバーが接地を報告できないため、浮遊型ノークリップ検出は無効です。"),
    "third_party_monitor": T("Events registered by other resources are monitored, not blocked: their handlers still run unless they check for cancellation.", "Eventos de outros resources são monitorados, não bloqueados: os handlers deles ainda rodam se não checarem cancelamento.", "Los eventos de otros resources se monitorean, no se bloquean: sus handlers siguen corriendo si no comprueban la cancelación.", "他リソースのイベントは監視のみでブロックできません。キャンセルを確認しないハンドラは実行されます。"),
    "txadmin_no_api": T("txAdmin has no public ban API for resources: its bans and warnings are mirrored to Discord, and bans issued here use the package's own ban list.", "O txAdmin não tem API pública de ban para resources: bans e avisos dele vão para o Discord, e bans daqui usam a lista própria do pacote.", "txAdmin no tiene API pública de ban para resources: sus bans y avisos se reflejan en Discord, y los bans de aquí usan la lista propia del paquete.", "txAdminにはリソース向けの公開BAN APIがありません。BANと警告はDiscordへミラーし、ここでのBANは独自リストを使います。"),
    "vrp_polling": T("vRP and vRPex have no stable event for money changes: balances are polled and compared with the hooked events.", "vRP e vRPex não têm evento estável para mudança de dinheiro: saldos são consultados e comparados com os eventos ligados.", "vRP y vRPex no tienen un evento estable para cambios de dinero: los saldos se consultan y se comparan con los eventos enganchados.", "vRP/vRPexには所持金変更の安定したイベントがないため、残高をポーリングしてフックイベントと照合します。"),
    "needs_relay": T("The game cannot set an Authorization header or compute HMAC: a small local relay (included) adds the key and signature.", "O jogo não define header Authorization nem calcula HMAC: um relay local pequeno (incluído) adiciona chave e assinatura.", "El juego no puede poner el header Authorization ni calcular HMAC: un relay local pequeño (incluido) añade la clave y la firma.", "ゲーム側でAuthorizationヘッダーやHMACが使えないため、同梱の小さなローカルリレーが鍵と署名を付与します。"),
    "pawn_requests": T("The HTTP plugin API names differ between pawn-requests builds: the calls are isolated in one function (Vk_Post) for a quick fix.", "Os nomes da API HTTP variam entre builds do pawn-requests: as chamadas ficam em uma função (Vk_Post) para ajuste rápido.", "Los nombres de la API HTTP varían entre builds de pawn-requests: las llamadas están aisladas en una función (Vk_Post) para ajustarlas rápido.", "pawn-requestsのビルドによってHTTP API名が異なります。呼び出しは1つの関数（Vk_Post）に集約してあり、修正が容易です。"),
    "refs_needed": T("Build against the game or loader DLLs from your own server install; they are not redistributed here.", "Compile contra as DLLs do jogo ou do loader da sua instalação; elas não são redistribuídas aqui.", "Compila contra las DLL del juego o del loader de tu instalación; no se redistribuyen aquí.", "ビルドはご自身のサーバーのDLLを参照して行います。ここでは再配布しません。"),
    "ban_fallback": T("Bans are issued through the game's own admin command; with allow_ban off they become kicks.", "Bans usam o comando admin do próprio jogo; com allow_ban desligado viram expulsões.", "Los bans usan el comando admin del propio juego; con allow_ban apagado se convierten en expulsiones.", "BANはゲーム自身の管理コマンドを使い、allow_banが無効ならキックになります。"),
    "terms": T("Check the game's current terms of service for hosted-server mods before deploying.", "Confira os termos de serviço atuais do jogo sobre mods em servidores antes de usar.", "Revisa los términos de servicio actuales del juego sobre mods en servidores antes de desplegar.", "導入前に、ゲームの最新の利用規約（サーバー側MODについて）を確認してください。"),
    "replaces_fivem": T("Replaces the basic fivem integration of the main repository. Do not run both on one server.", "Substitui a integração fivem básica do repositório principal. Não rode as duas no mesmo servidor.", "Reemplaza la integración fivem básica del repositorio principal. No ejecutes las dos en el mismo servidor.", "メインリポジトリの基本fivem統合を置き換えます。同じサーバーで両方を動かさないでください。"),
    "no_shots": T("The platform reports no shots to the server here, so aimbot-class detectors have no input.", "A plataforma não informa tiros ao servidor aqui, então detectores de aimbot ficam sem dados.", "La plataforma no informa disparos al servidor aquí, así que los detectores de aimbot no tienen datos.", "ここでは射撃がサーバーへ報告されないため、エイムボット系検出に入力がありません。"),
    "log_driven": T("Driven by the server log and RCON: no positions or aim, only what the log prints.", "Baseado em log do servidor e RCON: sem posições nem mira, apenas o que o log imprime.", "Basado en el log del servidor y RCON: sin posiciones ni puntería, solo lo que imprime el log.", "サーバーログとRCONで動作します。位置やエイムはなく、ログに出る情報のみ。"),
    "api_names": T("Written from the loader's public API without a build here: expect to adjust a few names on the first compile.", "Escrito a partir da API pública do loader sem build aqui: espere ajustar alguns nomes no primeiro compile.", "Escrito a partir de la API pública del loader sin build aquí: espera ajustar algunos nombres en la primera compilación.", "ここではビルドせずローダーの公開APIから記述しています。初回ビルドでいくつか名前の調整が必要になる可能性があります。"),
}

# Steps and fixed sentences. {x} placeholders are filled by the renderer.
STEP = {
    "get": T("Get the folder `{dir}` from this repository (or build it: `{build}`).",
             "Obtenha a pasta `{dir}` deste repositório (ou compile: `{build}`).",
             "Obtén la carpeta `{dir}` de este repositorio (o compílala: `{build}`).",
             "このリポジトリから `{dir}` フォルダーを取得します（またはビルド: `{build}`）。"),
    "get_nobuild": T("Get the folder `{dir}` from this repository.",
                     "Obtenha a pasta `{dir}` deste repositório.",
                     "Obtén la carpeta `{dir}` de este repositorio.",
                     "このリポジトリから `{dir}` フォルダーを取得します。"),
    "copy": T("Install `{artifact}` into `{dest}` on the server.",
              "Instale `{artifact}` em `{dest}` no servidor.",
              "Instala `{artifact}` en `{dest}` en el servidor.",
              "`{artifact}` をサーバーの `{dest}` に配置します。"),
    "start": T("Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `{cfg}` is created.",
               "Inicie primeiro o servidor Valkyr (`valkyr-server`), anote URL e chave de ingest, depois inicie ou reinicie o servidor do jogo uma vez para criar `{cfg}`.",
               "Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `{cfg}`.",
               "まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `{cfg}` を生成します。"),
    "edit": T("Edit `{cfg}`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.",
              "Edite `{cfg}`: defina `base_url` e `api_key`, e `signing_secret` se usar assinatura. Deixe `enforce` desligado nos primeiros dias.",
              "Edita `{cfg}`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.",
              "`{cfg}` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。"),
    "restart": T("Restart the game server (or reload the plugin) so the settings apply.",
                 "Reinicie o servidor do jogo (ou recarregue o plugin) para aplicar as configurações.",
                 "Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.",
                 "ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。"),
    "v1": T("Look for a `[Valkyr]` line in the server console when it starts.",
            "Procure uma linha `[Valkyr]` no console do servidor ao iniciar.",
            "Busca una línea `[Valkyr]` en la consola del servidor al iniciar.",
            "起動時にサーバーコンソールへ `[Valkyr]` 行が出ることを確認します。"),
    "v2": T("Join with a test account and move around: `GET {base_url}/v1/health` should answer, and the match id from your config should appear in the Valkyr server log with accepted events.",
            "Entre com uma conta de teste e se mova: `GET {base_url}/v1/health` deve responder, e o match id da sua configuração deve aparecer no log do servidor Valkyr com eventos aceitos.",
            "Entra con una cuenta de prueba y muévete: `GET {base_url}/v1/health` debe responder y el match id de tu configuración debe aparecer en el log del servidor Valkyr con eventos aceptados.",
            "テストアカウントで参加して動き回り、`GET {base_url}/v1/health` が応答し、設定のmatch idが受理イベントとともにValkyrサーバーログに現れることを確認します。"),
    "v3": T("Switch `enforce` on only after the verdicts you saw in the log match what you expect.",
            "Ligue `enforce` somente depois que os vereditos vistos no log forem os esperados.",
            "Activa `enforce` solo cuando los veredictos vistos en el log sean los esperados.",
            "ログで見た判定が期待どおりになってから `enforce` を有効にします。"),
    "req_base": T("A running Valkyr server (any host the game server can reach).",
                  "Um servidor Valkyr em execução (qualquer host que o servidor do jogo alcance).",
                  "Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).",
                  "稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。"),
    "head": T("Valkyr server side integration for {game}.", "Integração server side do Valkyr para {game}.", "Integración server side de Valkyr para {game}.", "{game} 向けのValkyrサーバー側統合。"),
    "method": T("Method", "Método", "Método", "方式"),
    "category": T("Category", "Categoria", "Categoría", "カテゴリ"),
    "tags": T("Frameworks", "Frameworks", "Frameworks", "フレームワーク"),
    "more_main": T("This integration lives in the main Valkyr repository under `integrations/{id}`.",
                   "Esta integração fica no repositório principal do Valkyr em `integrations/{id}`.",
                   "Esta integración está en el repositorio principal de Valkyr en `integrations/{id}`.",
                   "この統合はValkyrメインリポジトリの `integrations/{id}` にあります。"),
}

PROBLEM = {
    "no_data": ("Nothing shows up in Valkyr", "Nada aparece no Valkyr", "No aparece nada en Valkyr", "Valkyrに何も届かない",
                "Check `base_url` (reachable from the game server, no trailing slash) and that the Valkyr server is running. Look for failed requests in the game console.",
                "Confira `base_url` (alcançável pelo servidor do jogo, sem barra final) e se o servidor Valkyr está rodando. Veja requisições falhas no console do jogo.",
                "Revisa `base_url` (alcanzable desde el servidor del juego, sin barra final) y que el servidor Valkyr esté en marcha. Busca peticiones fallidas en la consola del juego.",
                "`base_url`（ゲームサーバーから到達可能で末尾スラッシュなし）とValkyrサーバーの稼働を確認し、ゲームのコンソールで失敗リクエストを探します。"),
    "unauthorized": ("HTTP 401 or 403", "HTTP 401 ou 403", "HTTP 401 o 403", "HTTP 401/403",
                     "The `api_key` does not match the Valkyr server's ingest key, or `signing_secret` differs from the server's. Copy both again without spaces.",
                     "A `api_key` não confere com a chave de ingest do servidor Valkyr, ou `signing_secret` difere do servidor. Copie os dois de novo sem espaços.",
                     "La `api_key` no coincide con la clave de ingest del servidor Valkyr, o `signing_secret` difiere del servidor. Copia ambos de nuevo sin espacios.",
                     "`api_key` がValkyrサーバーの取り込みキーと一致しないか、`signing_secret` がサーバーと異なります。空白なしで再コピーしてください。"),
    "clock": ("Signature rejected after a while", "Assinatura rejeitada depois de um tempo", "Firma rechazada pasado un tiempo", "しばらくすると署名が拒否される",
              "The server clock drifted more than five minutes from the Valkyr server. Enable time sync (NTP) on both machines.",
              "O relógio do servidor desviou mais de cinco minutos do servidor Valkyr. Ative a sincronização de horário (NTP) nas duas máquinas.",
              "El reloj del servidor se desvió más de cinco minutos del servidor Valkyr. Activa la sincronización horaria (NTP) en ambas máquinas.",
              "サーバー時計がValkyrサーバーと5分以上ずれています。両方でNTP時刻同期を有効にしてください。"),
    "no_action": ("Verdicts appear in the log but nobody is kicked", "Vereditos aparecem no log mas ninguém é expulso", "Los veredictos salen en el log pero nadie es expulsado", "判定はログに出るが誰もキックされない",
                  "`enforce` is off (the default) or the verdict is below `min_action`. Turn `enforce` on after reviewing the log.",
                  "`enforce` está desligado (padrão) ou o veredito está abaixo de `min_action`. Ligue `enforce` depois de revisar o log.",
                  "`enforce` está apagado (por defecto) o el veredicto está por debajo de `min_action`. Activa `enforce` tras revisar el log.",
                  "`enforce` が無効（既定）か、判定が `min_action` 未満です。ログを確認してから `enforce` を有効にします。"),
    "ban_kick": ("A ban verdict only kicked the player", "Um veredito de ban apenas expulsou o jogador", "Un veredicto de ban solo expulsó al jugador", "BAN判定でキックだけされた",
                 "That is `allow_ban=false`, the safe default. Set `allow_ban=true` when you trust the engine on your server.",
                 "Isso é `allow_ban=false`, o padrão seguro. Use `allow_ban=true` quando confiar no motor no seu servidor.",
                 "Eso es `allow_ban=false`, el valor seguro por defecto. Usa `allow_ban=true` cuando confíes en el motor en tu servidor.",
                 "安全な既定値 `allow_ban=false` の動作です。エンジンを信頃できるようになったら `allow_ban=true` にします。"),
    "load": ("The plugin does not load", "O plugin não carrega", "El plugin no carga", "プラグインが読み込まれない",
             "Check the requirements above (loader and game versions) and read the first error in the server console: it names the missing dependency.",
             "Confira os requisitos acima (versões do loader e do jogo) e leia o primeiro erro no console: ele cita a dependência que falta.",
             "Revisa los requisitos de arriba (versiones del loader y del juego) y lee el primer error de la consola: nombra la dependencia que falta.",
             "上記の前提条件（ローダーとゲームのバージョン）を確認し、コンソールの最初のエラーを読んで不足している依存関係を特定します。"),
    "cost": ("Too many events or high CPU", "Muitos eventos ou CPU alta", "Demasiados eventos o CPU alta", "イベントが多い、CPU負荷が高い",
             "Lower `frame_hz` (4 is plenty) or raise `batch_size`. The queue is bounded and drops the oldest events instead of slowing the game.",
             "Reduza `frame_hz` (4 já é bastante) ou aumente `batch_size`. A fila é limitada e descarta os eventos mais antigos em vez de travar o jogo.",
             "Baja `frame_hz` (4 es suficiente) o sube `batch_size`. La cola está acotada y descarta los eventos más antiguos en vez de ralentizar el juego.",
             "`frame_hz`（4で十分）を下げるか `batch_size` を上げます。キューは上限付きで、ゲームを遅くせず古いイベントから破棄します。"),
}

# ---- option tables ----
# (key, default, en, pt, es, ja)
OPT_SDK = [
    ("base_url", "http://127.0.0.1:7420", "Address of the Valkyr server.", "Endereço do servidor Valkyr.", "Dirección del servidor Valkyr.", "Valkyrサーバーのアドレス。"),
    ("api_key", "change-me", "Bearer ingest key of the Valkyr server.", "Chave de ingest (Bearer) do servidor Valkyr.", "Clave de ingest (Bearer) del servidor Valkyr.", "Valkyrサーバーの取り込みキー（Bearer）。"),
    ("signing_secret", "(empty)", "When set, every request carries a Valkyr-Signature HMAC-SHA256 header.", "Se definido, toda requisição leva o header Valkyr-Signature HMAC-SHA256.", "Si se define, cada petición lleva el header Valkyr-Signature HMAC-SHA256.", "設定すると全リクエストにValkyr-Signature（HMAC-SHA256）ヘッダーが付きます。"),
    ("match_id", "default", "Name of the Valkyr match this server reports into. Use one per server or per round.", "Nome da partida Valkyr em que este servidor reporta. Use um por servidor ou rodada.", "Nombre de la partida Valkyr en la que reporta este servidor. Usa uno por servidor o ronda.", "このサーバーが報告するValkyrマッチ名。サーバーまたはラウンドごとに1つ。"),
    ("batch_size", "50", "Events per request.", "Eventos por requisição.", "Eventos por petición.", "1リクエストあたりのイベント数。"),
    ("flush_interval_ms", "500", "Longest wait before a partial batch is sent.", "Maior espera antes de enviar um lote parcial.", "Espera máxima antes de enviar un lote parcial.", "部分バッチを送るまでの最大待機時間。"),
    ("frame_hz", "4", "Movement ticks per player per second.", "Ticks de movimento por jogador por segundo.", "Ticks de movimiento por jugador por segundo.", "プレイヤーあたり毎秒の移動ティック数。"),
    ("max_events_per_second", "60", "Per player cap on non-movement events.", "Limite por jogador de eventos que não são movimento.", "Límite por jugador de eventos que no son movimiento.", "移動以外のイベントのプレイヤーごとの上限。"),
    ("max_queue", "5000", "Bounded queue; the oldest events are dropped and counted when it fills.", "Fila limitada; os eventos mais antigos são descartados e contados quando enche.", "Cola acotada; los eventos más antiguos se descartan y se cuentan cuando se llena.", "上限付きキュー。満杯時は古いイベントを破棄しカウントします。"),
    ("max_attempts", "5", "Retries for network errors, 429 and 5xx (never for other 4xx).", "Tentativas para erros de rede, 429 e 5xx (nunca para outros 4xx).", "Reintentos para errores de red, 429 y 5xx (nunca para otros 4xx).", "ネットワークエラー・429・5xxの再試行回数（他の4xxは再試行しません）。"),
    ("retry_base_ms", "500", "First retry delay, doubled each attempt.", "Atraso da primeira nova tentativa, dobra a cada tentativa.", "Retraso del primer reintento, se duplica en cada intento.", "最初の再試行間隔。試行ごとに2倍になります。"),
    ("timeout_ms", "5000", "HTTP timeout.", "Timeout HTTP.", "Timeout HTTP.", "HTTPタイムアウト。"),
    ("poll_interval_ms", "2000", "How often the verdict action feed is polled.", "Frequência de consulta do feed de ações de veredito.", "Frecuencia de consulta del feed de acciones de veredicto.", "判定アクションフィードのポーリング間隔。"),
    ("min_action", "review", "Lowest verdict action that is acted on: log, review, shadow_queue, kick, restrict, ban.", "Menor ação de veredito executada: log, review, shadow_queue, kick, restrict, ban.", "Menor acción de veredicto que se ejecuta: log, review, shadow_queue, kick, restrict, ban.", "実行する最も低い判定アクション: log, review, shadow_queue, kick, restrict, ban。"),
    ("enforce", "false", "false: log and tell admins only. true: apply kicks and bans.", "false: apenas registrar e avisar admins. true: aplicar expulsões e bans.", "false: solo registrar y avisar a admins. true: aplicar expulsiones y bans.", "false: ログと管理者への通知のみ。true: キックとBANを実行。"),
    ("allow_ban", "false", "false: a ban verdict becomes a kick. true: it bans.", "false: veredito de ban vira expulsão. true: bane.", "false: un veredicto de ban se convierte en expulsión. true: banea.", "false: BAN判定はキックになります。true: BANします。"),
    ("restrict_minutes", "1440", "Length of the timed ban for a restrict verdict.", "Duração do ban temporário de um veredito restrict.", "Duración del ban temporal de un veredicto restrict.", "restrict判定の期限付きBANの長さ（分）。"),
    ("ping_warn_ms", "250", "Ping above this is reported as a connection quality signal.", "Ping acima disto é reportado como sinal de qualidade de conexão.", "Un ping por encima de esto se informa como señal de calidad de conexión.", "これを超えるPingは接続品質シグナルとして報告されます。"),
]

OPT_RP = [
    ("locale", "pt", "Language of alerts and in-game messages: pt, en, es.", "Idioma dos alertas e mensagens no jogo: pt, en, es.", "Idioma de las alertas y mensajes en el juego: pt, en, es.", "アラートとゲーム内メッセージの言語: pt, en, es。"),
    ("framework", "auto", "Framework adapter: auto detects the running one, or force one by name.", "Adaptador de framework: auto detecta o que está rodando, ou force um pelo nome.", "Adaptador de framework: auto detecta el que corre, o fuerza uno por nombre.", "フレームワークアダプター: autoは稼働中のものを検出、名前で強制も可能。"),
    ("valkyr.*", "see table above", "The same connection and delivery options as the SDK table (url, key, signing, batching, retries, polling).", "As mesmas opções de conexão e envio da tabela do SDK (url, chave, assinatura, lotes, retries, polling).", "Las mismas opciones de conexión y envío de la tabla del SDK (url, clave, firma, lotes, reintentos, polling).", "SDK表と同じ接続・送信オプション（URL、キー、署名、バッチ、再試行、ポーリング）。"),
    ("local_enforce", "false", "Apply kicks locally on strong local findings (firewall honeypots, blacklisted models) even before a Valkyr verdict.", "Aplicar expulsões localmente em achados locais fortes (honeypots, modelos proibidos) antes de um veredito Valkyr.", "Aplicar expulsiones localmente ante hallazgos locales fuertes (honeypots, modelos prohibidos) antes de un veredicto Valkyr.", "強いローカル検出（ハニーポット、禁止モデル）でValkyr判定前にキックを実行。"),
    ("discord.webhook", "(empty)", "Discord webhook URL for alerts. Empty disables Discord.", "URL do webhook do Discord para alertas. Vazio desativa o Discord.", "URL del webhook de Discord para alertas. Vacío desactiva Discord.", "アラート用Discord Webhook URL。空ならDiscord無効。"),
    ("firewall.events", "{}", "Per event rules: argument schema, rate, cooldown, distance, allowed roles. See config for examples.", "Regras por evento: esquema de argumentos, taxa, cooldown, distância, papéis permitidos. Veja exemplos no config.", "Reglas por evento: esquema de argumentos, tasa, cooldown, distancia, roles permitidos. Mira ejemplos en el config.", "イベントごとのルール（引数スキーマ、頻度、クールダウン、距離、許可ロール）。例は設定参照。"),
    ("firewall.honeypots", "list", "Event names no honest client calls. One hit is a strong signal.", "Nomes de eventos que nenhum cliente honesto chama. Um acerto é sinal forte.", "Nombres de eventos que ningún cliente honesto llama. Un acierto es una señal fuerte.", "正常なクライアントが呼ばないイベント名。1回で強いシグナル。"),
    ("state.blacklist", "lists", "Blacklisted vehicle, object, ped, weapon and explosion types or models.", "Veículos, objetos, peds, armas e explosões proibidos (tipos ou modelos).", "Vehículos, objetos, peds, armas y explosiones prohibidos (tipos o modelos).", "禁止する車両・オブジェクト・ペッド・武器・爆発の種類やモデル。"),
    ("economy.*", "sane caps", "Per event and per minute gain caps, job payout caps per job, item rate and count limits, blacklisted items.", "Limites de ganho por evento e por minuto, teto de pagamento por emprego, taxa e quantidade de itens, itens proibidos.", "Límites de ganancia por evento y por minuto, tope de pago por trabajo, tasa y cantidad de objetos, objetos prohibidos.", "イベントごと・毎分の獲得上限、職業ごとの報酬上限、アイテム頻度・数の制限、禁止アイテム。"),
]
