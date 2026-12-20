//! App-side media clients: image AI, remove.bg, SVG generation, vectorization, stock photos.
//!
//! Ported from `src/app/editor/image-ai/*`, `src/app/editor/vectorize/*`,
//! `src/app/editor/photos/*` and `packages/core/src/tools/stock-photo/providers.ts` (minus Vue
//! dialogs and settings UI). All network traffic goes through [`http::HttpClient`]: the app
//! supplies [`http::UreqHttp`] (desktop) or a recording fake for replays and tests.

pub mod credentials;
pub mod error;
pub mod http;
pub mod image_ai;
pub mod js;
pub mod palette;
pub mod photo_search;
pub mod stock_photo;
pub mod vectorize;

pub use error::MediaError;
