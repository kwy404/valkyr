// Package valkyr is a server side SDK that streams game events to a Valkyr
// anti-cheat server and hands verdicts to the game. Standard library only.
// Protocol: docs/PROTOCOL.md. MIT OR Apache-2.0.
package valkyr

import (
	"bytes"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Fnv1a64 is the stable 64 bit id for account strings (uuid, name).
func Fnv1a64(s string) uint64 {
	h := uint64(0xcbf29ce484222325)
	for i := 0; i < len(s); i++ {
		h ^= uint64(s[i])
		h *= 0x100000001b3
	}
	return h
}

func mac(secret []byte, tMs int64, body []byte) []byte {
	m := hmac.New(sha256.New, secret)
	m.Write([]byte(strconv.FormatInt(tMs, 10)))
	m.Write([]byte("."))
	m.Write(body)
	return m.Sum(nil)
}

// SignHeader returns a Valkyr-Signature header value.
func SignHeader(secret string, tMs int64, body []byte) string {
	return fmt.Sprintf("t=%d,v1=%s", tMs, hex.EncodeToString(mac([]byte(secret), tMs, body)))
}

// VerifySignature checks a Valkyr-Signature header against the raw body.
// toleranceMs <= 0 means the default of five minutes.
func VerifySignature(secret, header string, body []byte, nowMs, toleranceMs int64) bool {
	if toleranceMs <= 0 {
		toleranceMs = 300000
	}
	var t int64
	haveT := false
	var macs []string
	for _, part := range strings.Split(header, ",") {
		kv := strings.SplitN(strings.TrimSpace(part), "=", 2)
		if len(kv) != 2 {
			continue
		}
		switch kv[0] {
		case "t":
			v, err := strconv.ParseInt(kv[1], 10, 64)
			if err == nil {
				t, haveT = v, true
			}
		case "v1":
			macs = append(macs, kv[1])
		}
	}
	if !haveT || len(macs) == 0 {
		return false
	}
	d := nowMs - t
	if d < 0 {
		d = -d
	}
	if d > toleranceMs {
		return false
	}
	want := mac([]byte(secret), t, body)
	for _, m := range macs {
		got, err := hex.DecodeString(m)
		if err == nil && hmac.Equal(want, got) {
			return true
		}
	}
	return false
}

// Actions in increasing severity.
var actionOrder = []string{"none", "log", "review", "shadow_queue", "kick", "restrict", "ban"}

// ActionRank orders verdict actions.
func ActionRank(a string) int {
	for i, x := range actionOrder {
		if x == a {
			return i
		}
	}
	return 0
}

// Vec3 is a position in meters, Y up.
type Vec3 struct {
	X float64 `json:"x"`
	Y float64 `json:"y"`
	Z float64 `json:"z"`
}

// Verdict is one decision of the server.
type Verdict struct {
	Player       uint64  `json:"player"`
	Action       string  `json:"action"`
	Reason       string  `json:"reason"`
	Probability  float64 `json:"probability"`
	Trust        float64 `json:"trust"`
	ServerTimeMs uint64  `json:"server_time_ms"`
}

// Options configures a Client. Zero values take the defaults of PROTOCOL.md.
type Options struct {
	BaseURL            string
	APIKey             string
	SigningSecret      string
	MatchID            string
	BatchSize          int
	FlushInterval      time.Duration
	FrameHz            float64
	MaxEventsPerSecond int
	MaxQueue           int
	MaxAttempts        int
	RetryBase          time.Duration
	Timeout            time.Duration
	PollInterval       time.Duration
	MinAction          string
	Enforce            bool
	AllowBan           bool
	RestrictMinutes    int
	PingWarnMs         int
	// OnVerdict is called from a worker goroutine.
	OnVerdict func(v Verdict, enforce bool)
	OnError   func(err error)
	// HTTPClient and Now exist for tests.
	HTTPClient *http.Client
	Now        func() time.Time
	Sleep      func(time.Duration)
}

// Client batches, signs and sends events and polls verdicts.
type Client struct {
	o Options

	mu        sync.Mutex
	queue     []map[string]any
	seq       map[uint64]uint64
	lastFrame map[uint64]int64
	budgetSec map[uint64]int64
	budgetN   map[uint64]int
	counters  map[string]float64
	seen      map[string]bool
	cursor    uint64
	dropped   int
	sent      int

	stop chan struct{}
	wg   sync.WaitGroup
}

// New creates a client.
func New(o Options) *Client {
	if o.BaseURL == "" {
		o.BaseURL = "http://127.0.0.1:7420"
	}
	if o.MatchID == "" {
		o.MatchID = "default"
	}
	if o.BatchSize <= 0 {
		o.BatchSize = 50
	}
	if o.FlushInterval <= 0 {
		o.FlushInterval = 500 * time.Millisecond
	}
	if o.FrameHz <= 0 {
		o.FrameHz = 4
	}
	if o.MaxEventsPerSecond <= 0 {
		o.MaxEventsPerSecond = 60
	}
	if o.MaxQueue <= 0 {
		o.MaxQueue = 5000
	}
	if o.MaxAttempts <= 0 {
		o.MaxAttempts = 5
	}
	if o.RetryBase <= 0 {
		o.RetryBase = 500 * time.Millisecond
	}
	if o.Timeout <= 0 {
		o.Timeout = 5 * time.Second
	}
	if o.PollInterval <= 0 {
		o.PollInterval = 2 * time.Second
	}
	if o.MinAction == "" {
		o.MinAction = "review"
	}
	if o.RestrictMinutes <= 0 {
		o.RestrictMinutes = 1440
	}
	if o.PingWarnMs <= 0 {
		o.PingWarnMs = 250
	}
	if o.HTTPClient == nil {
		o.HTTPClient = &http.Client{Timeout: o.Timeout}
	}
	if o.Now == nil {
		o.Now = time.Now
	}
	if o.Sleep == nil {
		o.Sleep = time.Sleep
	}
	o.BaseURL = strings.TrimRight(o.BaseURL, "/")
	return &Client{
		o: o, seq: map[uint64]uint64{}, lastFrame: map[uint64]int64{}, budgetSec: map[uint64]int64{},
		budgetN: map[uint64]int{}, counters: map[string]float64{}, seen: map[string]bool{},
	}
}

// Start launches the flush and poll goroutines.
func (c *Client) Start() {
	c.mu.Lock()
	if c.stop != nil {
		c.mu.Unlock()
		return
	}
	c.stop = make(chan struct{})
	stop := c.stop
	c.mu.Unlock()
	c.wg.Add(2)
	go func() {
		defer c.wg.Done()
		t := time.NewTicker(c.o.FlushInterval)
		defer t.Stop()
		for {
			select {
			case <-stop:
				return
			case <-t.C:
				c.Flush()
			}
		}
	}()
	go func() {
		defer c.wg.Done()
		t := time.NewTicker(c.o.PollInterval)
		defer t.Stop()
		for {
			select {
			case <-stop:
				return
			case <-t.C:
				c.Poll()
			}
		}
	}()
}

// Stop ends the goroutines and flushes what is left.
func (c *Client) Stop() {
	c.mu.Lock()
	stop := c.stop
	c.stop = nil
	c.mu.Unlock()
	if stop != nil {
		close(stop)
		c.wg.Wait()
	}
	c.Flush()
}

// Stats returns events sent and dropped so far.
func (c *Client) Stats() (sent, dropped int) {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.sent, c.dropped
}

func (c *Client) nowMs() int64 { return c.o.Now().UnixMilli() }

func (c *Client) push(ev map[string]any) {
	c.mu.Lock()
	if len(c.queue) >= c.o.MaxQueue {
		c.queue = c.queue[1:]
		c.dropped++
	}
	c.queue = append(c.queue, ev)
	c.mu.Unlock()
}

// allow caps events per player and second. Caller holds no lock.
func (c *Client) allow(player uint64) bool {
	sec := c.nowMs() / 1000
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.budgetSec[player] != sec {
		c.budgetSec[player] = sec
		c.budgetN[player] = 0
	}
	c.budgetN[player]++
	return c.budgetN[player] <= c.o.MaxEventsPerSecond
}

// Spawn reports a join, respawn or teleport.
func (c *Client) Spawn(player uint64, pos Vec3, team uint32) {
	c.push(map[string]any{"type": "spawn", "player": player, "server_time_ms": c.nowMs(), "position": pos, "team": team})
}

// Frame reports a position tick. It returns false when it was rate limited.
func (c *Client) Frame(player uint64, pos Vec3, yaw, pitch float64, onGround, jump bool) bool {
	now := c.nowMs()
	c.mu.Lock()
	if float64(now-c.lastFrame[player]) < 1000.0/c.o.FrameHz {
		c.mu.Unlock()
		return false
	}
	c.lastFrame[player] = now
	seq := c.seq[player]
	c.seq[player] = seq + 1
	c.mu.Unlock()
	c.push(map[string]any{
		"type": "frame", "player": player, "seq": seq, "client_time_ms": now, "server_time_ms": now,
		"position": pos, "yaw": yaw, "pitch": pitch, "on_ground": onGround, "jump": jump,
	})
	return true
}

// ShotInfo describes a shot.
type ShotInfo struct {
	Weapon    uint32
	Yaw       float64
	Pitch     float64
	Target    *uint64
	Bone      string // "head", "body", "limb" or empty
	LatencyMs uint32
}

// Shot reports a shot or swing.
func (c *Client) Shot(player uint64, s ShotInfo) {
	if !c.allow(player) {
		return
	}
	now := c.nowMs()
	ev := map[string]any{
		"type": "shot", "player": player, "server_time_ms": now, "client_time_ms": now,
		"weapon": s.Weapon, "yaw": s.Yaw, "pitch": s.Pitch, "latency_ms": s.LatencyMs,
	}
	if s.Target != nil {
		ev["target"] = *s.Target
	}
	if s.Bone != "" {
		ev["bone"] = s.Bone
	}
	c.push(ev)
}

// Ability reports a cooldown limited ability.
func (c *Client) Ability(player uint64, ability uint32) {
	if c.allow(player) {
		c.push(map[string]any{"type": "ability", "player": player, "server_time_ms": c.nowMs(), "ability": ability})
	}
}

// Economy reports a resource change.
func (c *Client) Economy(player uint64, resource string, delta, balance float64, reason string) {
	if c.allow(player) {
		c.push(map[string]any{"type": "economy", "player": player, "server_time_ms": c.nowMs(),
			"resource": resource, "delta": delta, "balance": balance, "reason": reason})
	}
}

func (c *Client) counter(player uint64, resource, reason string) {
	k := strconv.FormatUint(player, 10) + ":" + resource
	c.mu.Lock()
	c.counters[k]++
	n := c.counters[k]
	c.mu.Unlock()
	c.Economy(player, resource, 1, n, reason)
}

// Kill counts a kill for the killer.
func (c *Client) Kill(killer uint64) { c.counter(killer, "kills", "") }

// Death counts a death for the victim.
func (c *Client) Death(victim uint64) { c.counter(victim, "deaths", "") }

// Chat counts a chat message. Only its length is sent, never the text.
func (c *Client) Chat(player uint64, length int) {
	c.counter(player, "chat_messages", "len="+strconv.Itoa(length))
}

// Item reports the life cycle of a unique item. from and to may be nil.
func (c *Client) Item(item uint64, action string, from, to *uint64) {
	ev := map[string]any{"type": "item", "server_time_ms": c.nowMs(), "item": item, "action": action}
	if from != nil {
		ev["from"] = *from
	}
	if to != nil {
		ev["to"] = *to
	}
	c.push(ev)
}

// Ping reports latency and loss; only unusual values become events.
func (c *Client) Ping(player uint64, pingMs int, lossPct float64) {
	var sig []string
	if pingMs > c.o.PingWarnMs {
		sig = append(sig, "high_ping")
	}
	if lossPct > 5 {
		sig = append(sig, "packet_loss")
	}
	if len(sig) > 0 && c.allow(player) {
		c.push(map[string]any{"type": "client", "player": player, "server_time_ms": c.nowMs(), "problems": []string{}, "signals": sig})
	}
}

// EndMatch sends match_end, flushes and asks for end of match verdicts.
func (c *Client) EndMatch() {
	c.push(map[string]any{"type": "match_end", "server_time_ms": c.nowMs()})
	c.Flush()
	status, body := c.request("POST", "/v1/matches/"+c.o.MatchID+"/end", []byte("{}"))
	if status == 200 {
		var r struct {
			Verdicts []Verdict `json:"verdicts"`
		}
		if json.Unmarshal(body, &r) == nil {
			c.handle(r.Verdicts)
		}
	}
}

func (c *Client) request(method, path string, body []byte) (int, []byte) {
	delay := c.o.RetryBase
	for attempt := 1; attempt <= c.o.MaxAttempts; attempt++ {
		req, err := http.NewRequest(method, c.o.BaseURL+path, bytes.NewReader(body))
		if err != nil {
			c.fail(err)
			return 0, nil
		}
		req.Header.Set("Authorization", "Bearer "+c.o.APIKey)
		req.Header.Set("Content-Type", "application/json")
		if body != nil && c.o.SigningSecret != "" {
			req.Header.Set("Valkyr-Signature", SignHeader(c.o.SigningSecret, c.nowMs(), body))
		}
		resp, err := c.o.HTTPClient.Do(req)
		if err == nil {
			data, _ := io.ReadAll(resp.Body)
			resp.Body.Close()
			if resp.StatusCode < 300 {
				return resp.StatusCode, data
			}
			if resp.StatusCode != 429 && resp.StatusCode < 500 {
				c.fail(fmt.Errorf("valkyr http %d: %s", resp.StatusCode, data))
				return 0, nil
			}
		} else if attempt == c.o.MaxAttempts {
			c.fail(err)
		}
		if attempt < c.o.MaxAttempts {
			c.o.Sleep(delay)
			delay *= 2
		}
	}
	return 0, nil
}

// Flush sends everything queued, in batches.
func (c *Client) Flush() {
	for {
		c.mu.Lock()
		n := c.o.BatchSize
		if n > len(c.queue) {
			n = len(c.queue)
		}
		batch := append([]map[string]any(nil), c.queue[:n]...)
		c.queue = c.queue[n:]
		c.mu.Unlock()
		if len(batch) == 0 {
			return
		}
		body, err := json.Marshal(map[string]any{"events": batch})
		if err != nil {
			c.fail(err)
			continue
		}
		status, data := c.request("POST", "/v1/matches/"+c.o.MatchID+"/events", body)
		c.mu.Lock()
		if status == 0 {
			c.dropped += len(batch)
		} else {
			c.sent += len(batch)
		}
		c.mu.Unlock()
		if status != 0 {
			var r struct {
				Verdicts []Verdict `json:"verdicts"`
			}
			if json.Unmarshal(data, &r) == nil {
				c.handle(r.Verdicts)
			}
		}
	}
}

// Poll fetches queued actions newer than the cursor.
func (c *Client) Poll() {
	c.mu.Lock()
	since := c.cursor
	c.mu.Unlock()
	status, data := c.request("GET", "/v1/actions?since="+strconv.FormatUint(since, 10), nil)
	if status == 0 {
		return
	}
	var r struct {
		Actions []struct {
			ID     uint64 `json:"id"`
			Player uint64 `json:"player"`
			Action string `json:"action"`
			Reason string `json:"reason"`
		} `json:"actions"`
		Cursor uint64 `json:"cursor"`
	}
	if json.Unmarshal(data, &r) != nil {
		return
	}
	var vs []Verdict
	c.mu.Lock()
	for _, a := range r.Actions {
		if a.ID > c.cursor {
			c.cursor = a.ID
		}
		vs = append(vs, Verdict{Player: a.Player, Action: a.Action, Reason: a.Reason})
	}
	if r.Cursor > c.cursor {
		c.cursor = r.Cursor
	}
	c.mu.Unlock()
	c.handle(vs)
}

func (c *Client) handle(vs []Verdict) {
	for _, v := range vs {
		if ActionRank(v.Action) < ActionRank(c.o.MinAction) {
			continue
		}
		key := fmt.Sprintf("%d:%s:%d:%s", v.Player, v.Action, v.ServerTimeMs, v.Reason)
		c.mu.Lock()
		dup := c.seen[key]
		c.seen[key] = true
		if len(c.seen) > 4096 {
			c.seen = map[string]bool{}
		}
		c.mu.Unlock()
		if dup {
			continue
		}
		if c.o.OnVerdict != nil {
			c.o.OnVerdict(v, c.o.Enforce)
		}
	}
}

func (c *Client) fail(err error) {
	if c.o.OnError != nil {
		c.o.OnError(err)
	}
}
