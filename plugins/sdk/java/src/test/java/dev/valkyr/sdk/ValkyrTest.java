package dev.valkyr.sdk;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class ValkyrTest {
    @Test
    void vectors() {
        assertEquals("10993481095083297986", Long.toUnsignedString(Signing.fnv1a64("valkyr")));
        assertEquals("14695981039346656037", Long.toUnsignedString(Signing.fnv1a64("")));
        byte[] body = "{\"id\":\"evt_1\",\"type\":\"verdict\",\"created_ms\":1,\"data\":{}}".getBytes(StandardCharsets.UTF_8);
        String h = Signing.signHeader("my-shared-secret", 1700000000000L, body);
        assertEquals("t=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542", h);
        assertTrue(Signing.verify("my-shared-secret", h, body, 1700000001000L, 300000));
        assertFalse(Signing.verify("my-shared-secret", h, body, 1700000500000L, 300000));
    }

    @Test
    void jsonKeepsUnsigned() {
        assertEquals("10993481095083297986", Json.write(Json.u64(Signing.fnv1a64("valkyr"))));
        Object p = Json.parse("{\"player\":76561198000000001,\"x\":[1,2.5,\"a\\n\"]}");
        assertEquals(76561198000000001L, ((Map<?, ?>) p).get("player"));
    }

    @Test
    void pipeline() {
        final long[] clock = {1000000};
        final List<String> bodies = new ArrayList<String>();
        final int[] fails = {1};
        final List<Valkyr.Verdict> got = new ArrayList<Valkyr.Verdict>();
        ValkyrConfig cfg = new ValkyrConfig();
        cfg.signingSecret = "s";
        cfg.matchId = "m1";
        cfg.retryBaseMs = 1;
        cfg.frameHz = 2;
        Valkyr v = new Valkyr(cfg, (vd, enforce) -> {
            assertFalse(enforce);
            got.add(vd);
        }, null, () -> clock[0], (m, u, h, b) -> {
            if (m.equals("GET")) {
                return new Object[] {200, "{\"actions\":[{\"id\":5,\"player\":7,\"action\":\"kick\",\"reason\":\"r\"}],\"cursor\":5}"};
            }
            if (fails[0] > 0) {
                fails[0]--;
                return new Object[] {503, ""};
            }
            assertTrue(Signing.verify("s", h.get("Valkyr-Signature"), b, clock[0], 1000));
            bodies.add(new String(b, StandardCharsets.UTF_8));
            return new Object[] {200, "{\"accepted\":3,\"verdicts\":[{\"player\":7,\"action\":\"log\"},{\"player\":7,\"action\":\"shadow_queue\",\"reason\":\"x\"}]}"};
        });
        assertTrue(v.frame(7, 0, 0, 0, 0, 0, true, false));
        assertFalse(v.frame(7, 0, 0, 0, 0, 0, true, false));
        clock[0] += 600;
        assertTrue(v.frame(7, 1, 0, 0, 0, 0, true, false));
        v.chat(7, 12);
        v.flush();
        assertEquals(1, bodies.size());
        assertTrue(bodies.get(0).contains("\"resource\":\"chat_messages\""));
        assertEquals(1, got.size());
        assertEquals("shadow_queue", got.get(0).action);
        v.poll();
        assertEquals("kick", got.get(1).action);
    }
}
