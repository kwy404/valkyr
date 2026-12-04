<?php
declare(strict_types=1);

namespace valkyr;

use pocketmine\event\Listener;
use pocketmine\event\entity\EntityDamageByEntityEvent;
use pocketmine\event\player\PlayerChatEvent;
use pocketmine\event\player\PlayerDeathEvent;
use pocketmine\event\player\PlayerJoinEvent;
use pocketmine\player\Player;
use pocketmine\plugin\PluginBase;
use pocketmine\scheduler\ClosureTask;
use pocketmine\scheduler\AsyncTask;
use pocketmine\utils\Internet;

/** PocketMine-MP 5. Server side. Network calls run in AsyncTasks, the main thread never waits. */
final class Main extends PluginBase implements Listener {
	private array $queue = [];
	private array $seq = [];
	private int $cursor = 0;
	private int $dropped = 0;
	private bool $busy = false;

	public static function id(Player $p): string {
		// FNV-1a 64 of the UUID, as an unsigned decimal string
		$h = gmp_init("0xcbf29ce484222325");
		$mask = gmp_init("0xffffffffffffffff");
		$prime = gmp_init("0x100000001b3");
		foreach (str_split($p->getUniqueId()->toString()) as $c) {
			$h = gmp_and(gmp_mul(gmp_xor($h, ord($c)), $prime), $mask);
		}
		return gmp_strval($h);
	}

	protected function onEnable(): void {
		$this->saveDefaultConfig();
		$this->getServer()->getPluginManager()->registerEvents($this, $this);
		$hz = max(1, (int) $this->getConfig()->get("frame_hz", 4));
		$this->getScheduler()->scheduleRepeatingTask(new ClosureTask(function (): void { $this->frames(); }), max(1, intdiv(20, $hz)));
		$this->getScheduler()->scheduleRepeatingTask(new ClosureTask(function (): void { $this->flush(); }), 10);
		$this->getScheduler()->scheduleRepeatingTask(new ClosureTask(function (): void { $this->poll(); }), 40);
	}

	private function push(array $ev): void {
		if (count($this->queue) >= (int) $this->getConfig()->get("max_queue", 3000)) { array_shift($this->queue); $this->dropped++; }
		$this->queue[] = $ev;
	}

	private function now(): int { return (int) (microtime(true) * 1000); }

	private function frames(): void {
		foreach ($this->getServer()->getOnlinePlayers() as $p) {
			$id = self::id($p);
			$l = $p->getLocation();
			$this->push(["type" => "frame", "player" => "@@$id@@", "seq" => $this->seq[$id] = ($this->seq[$id] ?? 0) + 1,
				"client_time_ms" => $this->now(), "server_time_ms" => $this->now(),
				"position" => ["x" => $l->x, "y" => $l->y, "z" => $l->z], "yaw" => $l->yaw, "pitch" => $l->pitch,
				"on_ground" => $p->isOnGround(), "jump" => false]);
		}
	}

	public function onJoin(PlayerJoinEvent $e): void {
		$l = $e->getPlayer()->getLocation();
		$this->push(["type" => "spawn", "player" => "@@" . self::id($e->getPlayer()) . "@@", "server_time_ms" => $this->now(),
			"position" => ["x" => $l->x, "y" => $l->y, "z" => $l->z], "team" => 0]);
	}

	public function onChat(PlayerChatEvent $e): void {
		$this->push(["type" => "economy", "player" => "@@" . self::id($e->getPlayer()) . "@@", "server_time_ms" => $this->now(),
			"resource" => "chat_messages", "delta" => 1, "balance" => 0, "reason" => "len=" . strlen($e->getMessage())]);
	}

	public function onDeath(PlayerDeathEvent $e): void {
		$this->push(["type" => "economy", "player" => "@@" . self::id($e->getPlayer()) . "@@", "server_time_ms" => $this->now(),
			"resource" => "deaths", "delta" => 1, "balance" => 0, "reason" => ""]);
	}

	/** @priority MONITOR */
	public function onHit(EntityDamageByEntityEvent $e): void {
		$a = $e->getDamager();
		if (!$a instanceof Player) return;
		$l = $a->getLocation();
		$ev = ["type" => "shot", "player" => "@@" . self::id($a) . "@@", "server_time_ms" => $this->now(), "client_time_ms" => $this->now(),
			"weapon" => 0, "yaw" => $l->yaw, "pitch" => $l->pitch, "latency_ms" => $a->getNetworkSession()->getPing() ?? 0];
		$t = $e->getEntity();
		if ($t instanceof Player) { $ev["target"] = "@@" . self::id($t) . "@@"; $ev["bone"] = "body"; }
		$this->push($ev);
	}

	private function headers(string $body): array {
		$h = ["Authorization: Bearer " . $this->getConfig()->get("api_key", ""), "Content-Type: application/json"];
		$secret = (string) $this->getConfig()->get("signing_secret", "");
		if ($secret !== "") {
			$t = (string) $this->now();
			$h[] = "Valkyr-Signature: t=$t,v1=" . hash_hmac("sha256", "$t.$body", $secret);
		}
		return $h;
	}

	private function flush(): void {
		if ($this->busy || count($this->queue) === 0) return;
		$batch = array_splice($this->queue, 0, (int) $this->getConfig()->get("batch_size", 40));
		// player ids exceed 2^53 as JSON numbers: emit them as bare integers
		$body = preg_replace('/"@@(\d+)@@"/', '$1', json_encode(["events" => $batch]));
		$url = rtrim((string) $this->getConfig()->get("base_url"), "/") . "/v1/matches/" . $this->getConfig()->get("match_id") . "/events";
		$this->busy = true;
		$this->getServer()->getAsyncPool()->submitTask(new HttpTask($url, $body, $this->headers($body), "events"));
	}

	private function poll(): void {
		$url = rtrim((string) $this->getConfig()->get("base_url"), "/") . "/v1/actions?since=" . $this->cursor;
		$this->getServer()->getAsyncPool()->submitTask(new HttpTask($url, null, ["Authorization: Bearer " . $this->getConfig()->get("api_key", "")], "actions"));
	}

	public function handleResponse(string $kind, ?string $text, bool $ok): void {
		if ($kind === "events") $this->busy = false;
		if (!$ok || $text === null) return;
		$text = preg_replace('/"player"\s*:\s*(\d+)/', '"player":"$1"', $text);
		$data = json_decode($text, true);
		$list = $data[$kind === "events" ? "verdicts" : "actions"] ?? [];
		$order = ["none", "log", "review", "shadow_queue", "kick", "restrict", "ban"];
		$min = array_search((string) $this->getConfig()->get("min_action", "review"), $order, true) ?: 0;
		foreach ($list as $v) {
			$rank = array_search($v["action"] ?? "none", $order, true) ?: 0;
			if ($rank < $min) continue;
			if (isset($v["id"])) $this->cursor = max($this->cursor, (int) $v["id"]);
			foreach ($this->getServer()->getOnlinePlayers() as $p) {
				if (self::id($p) !== (string) $v["player"]) continue;
				$this->getLogger()->info("verdict " . $v["action"] . " for " . $p->getName() . ": " . ($v["reason"] ?? ""));
				if (!$this->getConfig()->get("enforce", false)) continue;
				if (in_array($v["action"], ["kick", "restrict", "ban"], true)) {
					if ($v["action"] === "ban" && $this->getConfig()->get("allow_ban", false)) {
						$this->getServer()->getNameBans()->addBan($p->getName(), "valkyr", null, "valkyr");
					}
					$p->kick("Removed by the anti-cheat system");
				}
			}
		}
	}
}

final class HttpTask extends AsyncTask {
	public function __construct(private string $url, private ?string $body, private array $headers, private string $kind) {}

	public function onRun(): void {
		$r = $this->body === null
			? Internet::getURL($this->url, 5, $this->headers)
			: Internet::postURL($this->url, $this->body, 5, $this->headers);
		$this->setResult($r !== null && $r->getCode() < 400 ? $r->getBody() : null);
	}

	public function onCompletion(): void {
		$plugin = \pocketmine\Server::getInstance()->getPluginManager()->getPlugin("Valkyr");
		if ($plugin instanceof Main) $plugin->handleResponse($this->kind, $this->getResult(), $this->getResult() !== null);
	}
}
