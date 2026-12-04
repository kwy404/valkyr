//! The dashboard window: a tao window hosting the system web view.
//!
//! The page is served from memory through a custom protocol, never from
//! the network, under a strict content security policy. The window and
//! web view are destroyed when the dashboard closes, so the companion app
//! costs almost nothing while it sits in the tray.

use crate::UserEvent;
use std::borrow::Cow;
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder};
use wry::http::{header, Response, StatusCode};
use wry::{WebView, WebViewBuilder};

const INDEX: &str = include_str!("../ui/index.html");
const CSS: &str = include_str!("../ui/app.css");
const JS: &str = include_str!("../ui/app.js");

/// Content security policy: only our own in memory assets.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Resolves an asset path to its body and MIME type.
pub fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path.trim_start_matches('/') {
        "" | "index.html" => Some((INDEX, "text/html; charset=utf-8")),
        "app.css" => Some((CSS, "text/css; charset=utf-8")),
        "app.js" => Some((JS, "text/javascript; charset=utf-8")),
        _ => None,
    }
}

fn start_url() -> &'static str {
    if cfg!(any(windows, target_os = "android")) {
        "http://valkyr.localhost/index.html"
    } else {
        "valkyr://localhost/index.html"
    }
}

/// An open dashboard.
pub struct Dashboard {
    /// Kept first so the web view is dropped before its window.
    webview: WebView,
    window: Window,
}

impl Dashboard {
    /// Opens the window.
    pub fn open(
        target: &EventLoopWindowTarget<UserEvent>,
        proxy: EventLoopProxy<UserEvent>,
        title: &str,
    ) -> Result<Dashboard, String> {
        let icon = Icon::from_rgba(crate::icons::APP_ICON.to_vec(), 128, 128).ok();
        let mut wb = WindowBuilder::new()
            .with_title(title)
            .with_inner_size(LogicalSize::new(1120.0, 720.0))
            .with_min_inner_size(LogicalSize::new(880.0, 600.0))
            .with_window_icon(icon);
        #[cfg(target_os = "macos")]
        {
            use tao::platform::macos::WindowBuilderExtMacOS;
            wb = wb
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true);
        }
        #[cfg(not(target_os = "macos"))]
        {
            wb = wb.with_decorations(false);
        }
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowBuilderExtWindows;
            wb = wb.with_undecorated_shadow(true);
        }
        let window = wb.build(target).map_err(|e| e.to_string())?;
        let ipc_proxy = proxy.clone();
        let builder = WebViewBuilder::new()
            .with_background_color((11, 14, 24, 255))
            .with_devtools(cfg!(debug_assertions))
            .with_custom_protocol("valkyr".into(), |_id, req| {
                let path = req.uri().path().to_string();
                match asset(&path) {
                    Some((body, mime)) => Response::builder()
                        .header(header::CONTENT_TYPE, mime)
                        .header("Content-Security-Policy", CSP)
                        .header(header::CACHE_CONTROL, "no-store")
                        .body(Cow::Borrowed(body.as_bytes()))
                        .expect("static response"),
                    None => Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .body(Cow::Borrowed(&b""[..]))
                        .expect("static response"),
                }
            })
            .with_ipc_handler(move |req| {
                let _ = ipc_proxy.send_event(UserEvent::Ui(req.body().clone()));
            })
            // Links never navigate the dashboard away from its own page.
            .with_navigation_handler(|url| {
                url.starts_with("valkyr://") || url.starts_with("http://valkyr.localhost")
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_url(start_url());
        #[cfg(not(any(windows, target_os = "macos")))]
        let webview = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            builder
                .build_gtk(window.default_vbox().ok_or("no gtk box")?)
                .map_err(|e| e.to_string())?
        };
        #[cfg(any(windows, target_os = "macos"))]
        let webview = builder.build(&window).map_err(|e| e.to_string())?;
        Ok(Dashboard { webview, window })
    }

    /// Sends a JSON message to the page.
    pub fn push(&self, json: &str) {
        let _ = self
            .webview
            .evaluate_script(&format!("window.valkyr&&window.valkyr.receive({json})"));
    }

    /// The window.
    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Brings the window forward.
    pub fn focus(&self) {
        self.window.set_minimized(false);
        self.window.set_visible(true);
        self.window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_resolve_and_unknown_paths_do_not() {
        assert!(asset("/").unwrap().1.starts_with("text/html"));
        assert!(asset("/app.js").is_some());
        assert!(asset("/../secret").is_none());
        assert!(asset("/favicon.ico").is_none());
    }

    #[test]
    fn page_loads_nothing_external() {
        for (name, body) in [("index.html", INDEX), ("app.css", CSS), ("app.js", JS)] {
            let stripped = body.replace("http://www.w3.org/2000/svg", "");
            assert!(
                !stripped.contains("http://") && !stripped.contains("https://"),
                "{name} references the network"
            );
            assert!(
                !body.contains("<select")
                    && !body.contains("type=\"checkbox\"")
                    && !body.contains("type=\"radio\""),
                "{name} uses a native control"
            );
            for c in body.chars() {
                assert!(
                    c.is_ascii(),
                    "{name} contains non ASCII {c:?}; text belongs in i18n/"
                );
            }
        }
    }
}
