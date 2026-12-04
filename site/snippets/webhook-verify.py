import hashlib
import hmac
import time


def verify_valkyr(secret: bytes, header: str, body: bytes, tolerance_ms: int = 300_000) -> bool:
    """header: the Valkyr-Signature value. body: the raw request bytes."""
    fields = [p.strip().split("=", 1) for p in header.split(",") if "=" in p]
    t = next((v for k, v in fields if k == "t"), None)
    sigs = [v for k, v in fields if k == "v1"]
    if t is None or not t.isdigit() or not sigs:
        return False
    if abs(int(time.time() * 1000) - int(t)) > tolerance_ms:
        return False
    expected = hmac.new(secret, t.encode() + b"." + body, hashlib.sha256).hexdigest()
    return any(hmac.compare_digest(expected, s) for s in sigs)
