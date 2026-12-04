//! The review page served at `GET /review`.
//!
//! One HTML document styled with Monsoon and driven by Voodoo.js, both
//! loaded from pinned CDN URLs. The page's own script is inline and allowed
//! by a SHA-256 hash in the Content Security Policy, so no other script can
//! run. The juror's key is kept in `sessionStorage` only (gone when the tab
//! closes) and sent only to this server.

use crate::api::Reply;
use sha2::{Digest, Sha256};

const HTML: &str = include_str!("ui/review.html");
const SCRIPT: &str = include_str!("ui/review.js");
const SLOT: &str = "/*@APP@*/";

/// Pinned stylesheet.
pub const MONSOON_CSS: &str = "https://cdn.jsdelivr.net/npm/monsooncss@0.2.0/dist/monsoon.min.css";
/// Pinned script.
pub const VOODOO_JS: &str = "https://cdn.jsdelivr.net/npm/voodoojs@1.1.0/dist/voodoo.full.min.js";

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].iter().enumerate() {
            if i <= c.len() {
                out.push(T[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The full page with the script inlined.
pub fn html() -> String {
    HTML.replace(SLOT, SCRIPT)
}

/// Content Security Policy for the page.
pub fn csp() -> String {
    let hash = base64(&Sha256::digest(SCRIPT.as_bytes()));
    format!(
        "default-src 'none'; script-src 'sha256-{hash}' {VOODOO_JS}; style-src {MONSOON_CSS} 'unsafe-inline'; \
         connect-src 'self'; img-src 'self' data:; font-src https://cdn.jsdelivr.net; base-uri 'none'; \
         form-action 'none'; frame-ancestors 'none'"
    )
}

/// The `/review` reply.
pub fn page() -> Reply {
    Reply {
        status: 200,
        content_type: "text/html; charset=utf-8",
        headers: vec![
            ("Content-Security-Policy", csp()),
            ("X-Frame-Options", "DENY".into()),
        ],
        body: html().into_bytes(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn page_is_self_contained() {
        let h = html();
        assert!(h.contains(MONSOON_CSS));
        assert!(h.contains(VOODOO_JS));
        assert!(!h.contains(SLOT));
        assert!(h.contains("Built with"));
        for link in [
            "https://github.com/kwy404/monsoon",
            "https://github.com/kwy404/Voodoo.js",
            "https://github.com/kwy404/glyphfox",
        ] {
            assert!(h.contains(link), "{link}");
        }
        // Only the two pinned CDN files are loaded from elsewhere.
        for (i, _) in h.match_indices("https://") {
            let rest = &h[i..];
            let ok = rest.starts_with(MONSOON_CSS)
                || rest.starts_with(VOODOO_JS)
                || rest.starts_with("https://github.com/kwy404/")
                || rest.starts_with("http://www.w3.org/2000/svg");
            assert!(
                ok,
                "unexpected external reference: {}",
                &rest[..rest.len().min(60)]
            );
        }
        // No native looking controls.
        for bad in ["<select", "type=\"checkbox\"", "type=\"radio\"", "v-html"] {
            assert!(!h.contains(bad), "{bad}");
        }
        assert!(h.is_ascii());
        assert!(csp().contains("'sha256-"));
    }
}
