package valkyr

import (
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"
	"time"
)

func TestVectors(t *testing.T) {
	if Fnv1a64("valkyr") != 10993481095083297986 || Fnv1a64("") != 14695981039346656037 {
		t.Fatal("fnv1a64 vectors")
	}
	body := []byte(`{"id":"evt_1","type":"verdict","created_ms":1,"data":{}}`)
	h := SignHeader("my-shared-secret", 1700000000000, body)
	if h != "t=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542" {
		t.Fatal("signature vector", h)
	}
	if !VerifySignature("my-shared-secret", h, body, 1700000001000, 0) {
		t.Fatal("verify")
	}
	if VerifySignature("my-shared-secret", h, append(body, ' '), 1700000001000, 0) {
		t.Fatal("tampered body accepted")
	}
	if VerifySignature("my-shared-secret", h, body, 1700000500000, 0) {
		t.Fatal("stale accepted")
	}
}

func TestPipeline(t *testing.T) {
	var mu sync.Mutex
	fails := 1
	var bodies [][]byte
	var sigs []string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		defer mu.Unlock()
		if r.Method == "GET" {
			io.WriteString(w, `{"actions":[{"id":5,"player":76561198000000001,"action":"kick","reason":"r"}],"cursor":5}`)
			return
		}
		if fails > 0 {
			fails--
			w.WriteHeader(503)
			return
		}
		b, _ := io.ReadAll(r.Body)
		bodies = append(bodies, b)
		sigs = append(sigs, r.Header.Get("Valkyr-Signature"))
		io.WriteString(w, `{"accepted":3,"verdicts":[{"player":7,"action":"log"},{"player":7,"action":"shadow_queue","reason":"x"}]}`)
	}))
	defer srv.Close()

	clock := time.UnixMilli(1000000)
	var got []Verdict
	c := New(Options{BaseURL: srv.URL, APIKey: "k", SigningSecret: "s", MatchID: "m1", FrameHz: 2,
		Now: func() time.Time { return clock }, Sleep: func(time.Duration) {},
		OnVerdict: func(v Verdict, enforce bool) {
			if enforce {
				t.Error("enforce must default to false")
			}
			got = append(got, v)
		}})
	p := Vec3{}
	if !c.Frame(7, p, 0, 0, true, false) || c.Frame(7, p, 0, 0, true, false) {
		t.Fatal("frame rate limit")
	}
	clock = clock.Add(600 * time.Millisecond)
	c.Frame(7, p, 0, 0, true, false)
	c.Chat(7, 12)
	c.Flush()
	if len(bodies) != 1 {
		t.Fatalf("posts %d", len(bodies))
	}
	if !VerifySignature("s", sigs[0], bodies[0], clock.UnixMilli(), 1000) {
		t.Fatal("request signature")
	}
	var parsed struct {
		Events []map[string]any `json:"events"`
	}
	if err := json.Unmarshal(bodies[0], &parsed); err != nil || len(parsed.Events) != 3 || parsed.Events[2]["resource"] != "chat_messages" {
		t.Fatalf("events %v %v", parsed, err)
	}
	if len(got) != 1 || got[0].Action != "shadow_queue" {
		t.Fatalf("verdicts %v", got)
	}
	c.Poll()
	if len(got) != 2 || got[1].Action != "kick" || got[1].Player != 76561198000000001 {
		t.Fatalf("poll %v", got)
	}
}
