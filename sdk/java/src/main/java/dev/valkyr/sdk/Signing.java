package dev.valkyr.sdk;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/** Valkyr-Signature helpers and the stable account id hash. */
public final class Signing {
    private Signing() {}

    /** FNV-1a 64 over UTF-8, the id for account strings (uuid, name). */
    public static long fnv1a64(String text) {
        long h = 0xcbf29ce484222325L;
        for (byte b : text.getBytes(StandardCharsets.UTF_8)) {
            h ^= (b & 0xffL);
            h *= 0x100000001b3L;
        }
        return h;
    }

    private static byte[] mac(String secret, long tMs, byte[] body) {
        try {
            Mac m = Mac.getInstance("HmacSHA256");
            m.init(new SecretKeySpec(secret.getBytes(StandardCharsets.UTF_8), "HmacSHA256"));
            m.update(Long.toString(tMs).getBytes(StandardCharsets.US_ASCII));
            m.update((byte) '.');
            m.update(body);
            return m.doFinal();
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    private static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder();
        for (byte x : b) sb.append(String.format("%02x", x & 0xff));
        return sb.toString();
    }

    public static String signHeader(String secret, long tMs, byte[] body) {
        return "t=" + tMs + ",v1=" + hex(mac(secret, tMs, body));
    }

    public static boolean verify(String secret, String header, byte[] body, long nowMs, long toleranceMs) {
        if (header == null) return false;
        Long t = null;
        java.util.List<String> macs = new java.util.ArrayList<String>();
        for (String part : header.split(",")) {
            int i = part.indexOf('=');
            if (i < 0) continue;
            String k = part.substring(0, i).trim();
            String v = part.substring(i + 1).trim();
            if (k.equals("t")) {
                try { t = Long.parseLong(v); } catch (NumberFormatException ignored) { }
            } else if (k.equals("v1")) {
                macs.add(v.toLowerCase());
            }
        }
        if (t == null || macs.isEmpty() || Math.abs(nowMs - t) > toleranceMs) return false;
        byte[] want = hex(mac(secret, t, body)).getBytes(StandardCharsets.US_ASCII);
        for (String m : macs) {
            if (MessageDigest.isEqual(want, m.getBytes(StandardCharsets.US_ASCII))) return true;
        }
        return false;
    }
}
