//! The built-in browser's app logic for the native Pairdraw app (milestone 4, slice U7).
//!
//! Plain library crate (ADR-026): no Slint, no Skia, no bindings. The pure rules follow the TS
//! app at `003ed1ce49` (`src/app/browser/**`); the pure pieces are proven by `diff` through
//! `rust/app-browser-rs`, and the rest by Rust tests. The webview is behind one seam: [`Webview`]
//! (navigation, page script evaluation, screenshot, events, deadline timer), which U7's wry child
//! webview implements (ADR-018). Editor interactions go through [`BrowserEditor`] and
//! [`BrowserCanvas`].

pub mod act;
pub mod bridge;
pub mod browser_node;
pub mod editor;
pub mod import;
pub mod js;
pub mod mark;
pub mod node;
pub mod page_text;
pub mod read;
pub mod shot;
pub mod state;
pub mod toolbar;
pub mod tools;
pub mod url;
pub mod webview;
pub mod window;

pub use state::BrowserSessionState;
pub use webview::{ScriptRequest, Webview, WebviewChannel};
