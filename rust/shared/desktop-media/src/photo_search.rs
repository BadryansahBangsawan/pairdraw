//! The stock-photo picker state machine from `src/app/editor/photos/search.ts`, without Vue
//! reactivity (the app keeps `query`/`service` refs and the 300 ms debounce; this type holds the
//! query, page merging, picks cache, failure and load-more rules).

use crate::error::MediaError;
use crate::http::HttpClient;
use crate::js::trim_js;
use crate::stock_photo::{
    StockPhotoClient, StockPhotoResult, StockPhotoSearchOptions, StockPhotoService,
};

pub const PHOTO_SERVICE_STORAGE_KEY: &str = "pairdraw:photo-service";
pub const PHOTOS_PER_PAGE: f64 = 24.0;
pub const PLACED_PHOTO_SIZE: f64 = 1080.0;
pub const SEARCH_DEBOUNCE_MS: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhotoServiceDefinition {
    pub id: StockPhotoService,
    pub name: &'static str,
    pub key_url: &'static str,
    pub site_url: &'static str,
}

/// `PHOTO_SERVICES`: the services, where to get a key, and the site the picker credits.
pub const PHOTO_SERVICES: [PhotoServiceDefinition; 2] = [
    PhotoServiceDefinition {
        id: StockPhotoService::Unsplash,
        name: "Unsplash",
        key_url: "https://unsplash.com/oauth/applications",
        site_url: "https://unsplash.com/?utm_source=pairdraw&utm_medium=referral",
    },
    PhotoServiceDefinition {
        id: StockPhotoService::Pexels,
        name: "Pexels",
        key_url: "https://www.pexels.com/api/",
        site_url: "https://www.pexels.com",
    },
];

#[derive(Clone, Debug, PartialEq)]
struct Picks {
    service: StockPhotoService,
    photos: Vec<StockPhotoResult>,
    page: i64,
    has_more: bool,
}

/// The picker state after the reactive wiring settles. Sequential flows (`open`, a changed query
/// after the debounce, `loadMore`, service switch, a key becoming configured) call the matching
/// method; the app supplies the async scheduling.
#[derive(Clone, Debug)]
pub struct PhotoSearchState {
    pub query: String,
    pub service: StockPhotoService,
    pub photos: Vec<StockPhotoResult>,
    pub loading: bool,
    pub failed: bool,
    pub has_more: bool,
    page: i64,
    generation: u64,
    picks: Option<Picks>,
    unsplash_configured: bool,
    pexels_configured: bool,
}

impl PhotoSearchState {
    /// Starts on the stored service (`pairdraw:photo-service`, default `unsplash`).
    pub fn new(stored_service: Option<&str>) -> Self {
        Self {
            query: String::new(),
            service: StockPhotoService::parse(stored_service.unwrap_or("unsplash"))
                .unwrap_or(StockPhotoService::Unsplash),
            photos: Vec::new(),
            loading: false,
            failed: false,
            has_more: false,
            page: 0,
            generation: 0,
            picks: None,
            unsplash_configured: false,
            pexels_configured: false,
        }
    }

    pub fn service_configured(&self, service: StockPhotoService) -> bool {
        match service {
            StockPhotoService::Pexels => self.pexels_configured,
            StockPhotoService::Unsplash => self.unsplash_configured,
        }
    }

    pub fn set_service_configured(&mut self, service: StockPhotoService, configured: bool) {
        match service {
            StockPhotoService::Pexels => self.pexels_configured = configured,
            StockPhotoService::Unsplash => self.unsplash_configured = configured,
        }
    }

    /// `hasKey`: the chosen service's key status is `configured`.
    pub fn has_key(&self) -> bool {
        self.service_configured(self.service)
    }

    /// Changing the debounced search term: placeholders show from the first keystroke.
    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
        if self.has_key() {
            self.loading = true;
        }
    }

    /// Another service's photos must not stay pickable; the watcher clears them at once.
    pub fn set_service(&mut self, service: StockPhotoService) {
        self.service = service;
        self.generation += 1;
        self.photos.clear();
        self.has_more = false;
        self.failed = false;
        if self.has_key() {
            self.loading = true;
        }
    }

    fn show(&mut self, found: Vec<StockPhotoResult>, next: i64, more: bool) {
        self.page = next;
        let shown = if next == 1 {
            Vec::new()
        } else {
            self.photos.clone()
        };
        let mut photos = shown.clone();
        for photo in found {
            if !shown
                .iter()
                .any(|existing| existing.source_id == photo.source_id)
            {
                photos.push(photo);
            }
        }
        self.photos = photos;
        self.has_more = more;
    }

    /// Runs the debounced `load(1)` after a query/service/key change.
    pub fn load_first(&mut self, http: &mut dyn HttpClient, client: &mut StockPhotoClient) {
        self.load(http, client, 1);
    }

    /// One `load(next)` pass: uses the picks cache for an unchanged empty search, drops stale
    /// answers by generation, merges a new page without duplicate source ids, and records failures.
    pub fn load(&mut self, http: &mut dyn HttpClient, client: &mut StockPhotoClient, next: i64) {
        let term = trim_js(&self.query).to_owned();
        let provider = client.has_provider(self.service);
        self.generation += 1;
        let current = self.generation;
        if !provider {
            self.photos.clear();
            self.loading = false;
            self.failed = false;
            self.has_more = false;
            return;
        }
        if term.is_empty()
            && next == 1
            && let Some(picks) = self
                .picks
                .as_ref()
                .filter(|picks| picks.service == self.service)
        {
            self.photos = picks.photos.clone();
            self.page = picks.page;
            self.has_more = picks.has_more;
            self.loading = false;
            self.failed = false;
            return;
        }
        self.loading = true;
        self.failed = false;
        let options = StockPhotoSearchOptions {
            per_page: PHOTOS_PER_PAGE,
            page: Some(next.max(0) as f64),
            orientation: None,
            target_dim: PLACED_PHOTO_SIZE,
        };
        let result: Result<Vec<StockPhotoResult>, MediaError> = if term.is_empty() {
            client.browse(http, self.service, &options)
        } else {
            client.search(http, self.service, &term, &options)
        };
        if current != self.generation {
            return;
        }
        match result {
            Ok(found) => {
                let more = found.len() as f64 == PHOTOS_PER_PAGE;
                self.show(found, next, more);
                if term.is_empty() {
                    self.picks = Some(Picks {
                        service: self.service,
                        photos: self.photos.clone(),
                        page: self.page,
                        has_more: self.has_more,
                    });
                }
            }
            Err(_) => {
                self.failed = true;
                self.has_more = false;
            }
        }
        self.loading = false;
    }

    /// `open`: switch to a configured service when the chosen one has no key, and list its picks
    /// when photos are empty and nothing is loading.
    pub fn open(&mut self, http: &mut dyn HttpClient, client: &mut StockPhotoClient) {
        if !self.has_key()
            && let Some(configured) = PHOTO_SERVICES
                .iter()
                .find(|item| self.service_configured(item.id))
        {
            self.set_service(configured.id);
        }
        if self.photos.is_empty() && !self.loading {
            self.load(http, client, 1);
        }
    }

    /// `loadMore`: asks for the next page when one is available.
    pub fn load_more(&mut self, http: &mut dyn HttpClient, client: &mut StockPhotoClient) {
        if !self.loading && self.has_more {
            let next = self.page + 1;
            self.load(http, client, next);
        }
    }

    /// `find(id)`: the listed photo with that source id.
    pub fn find(&self, id: &str) -> Option<&StockPhotoResult> {
        self.photos.iter().find(|photo| photo.source_id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{RecordedHttp, ScriptedOutcome, ScriptedResponse};

    fn source_ids(state: &PhotoSearchState) -> Vec<&str> {
        state
            .photos
            .iter()
            .map(|photo| photo.source_id.as_str())
            .collect()
    }

    fn unsplash_photo_json(id: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "width": 100,
            "height": 200,
            "urls": { "raw": "r", "full": "f", "regular": "g", "small": "s", "thumb": "t" },
            "user": { "name": "Ann", "links": { "html": "https://unsplash.com/@ann" } },
            "links": { "html": format!("https://unsplash.com/photos/{id}"), "download_location": format!("https://api.unsplash.com/photos/{id}/download") }
        })
    }

    fn json_outcome(value: serde_json::Value) -> ScriptedOutcome {
        ScriptedOutcome::Response(ScriptedResponse::new(
            200,
            vec![("content-type".to_owned(), "application/json".to_owned())],
            serde_json::to_vec(&value).unwrap_or_default(),
        ))
    }

    fn unsplash_browse_response(ids: &[&str]) -> ScriptedOutcome {
        let list: Vec<serde_json::Value> = ids.iter().map(|id| unsplash_photo_json(id)).collect();
        json_outcome(serde_json::Value::Array(list))
    }

    fn unsplash_search_response(ids: &[&str]) -> ScriptedOutcome {
        let results: Vec<serde_json::Value> =
            ids.iter().map(|id| unsplash_photo_json(id)).collect();
        json_outcome(serde_json::json!({ "results": results }))
    }

    #[test]
    fn open_loads_picks_and_query_replaces_them_then_pages_merge() {
        let mut http = RecordedHttp::new([
            unsplash_browse_response(&["u1"]),
            unsplash_search_response(&["u2", "u1", "u2"]),
            unsplash_search_response(&["u3"]),
        ]);
        let mut client = StockPhotoClient::new();
        client.set_unsplash_access_key(Some("uk"));
        let mut state = PhotoSearchState::new(None);
        state.set_service_configured(StockPhotoService::Unsplash, true);

        state.open(&mut http, &mut client);
        assert_eq!(source_ids(&state), vec!["u1"]);
        assert!(!state.has_more);
        assert!(state.find("u1").is_some());

        state.set_query("cat");
        assert!(state.loading);
        state.load_first(&mut http, &mut client);
        // `show` keeps duplicates inside the new page, as the TS filter only dedupes against
        // the already shown photos.
        assert_eq!(source_ids(&state), vec!["u2", "u1", "u2"]);
        assert!(!state.loading);

        state.has_more = true;
        state.load_more(&mut http, &mut client);
        assert_eq!(source_ids(&state), vec!["u2", "u1", "u2", "u3"]);

        // Clearing the query shows the cached picks of page 1 without a request.
        state.set_query("");
        state.load_first(&mut http, &mut client);
        assert_eq!(source_ids(&state), vec!["u1"]);
    }

    #[test]
    fn failures_and_service_switch_clear_results() {
        let mut http = RecordedHttp::new([ScriptedOutcome::Network("fetch failed".to_owned())]);
        let mut client = StockPhotoClient::new();
        client.set_pexels_api_key(Some("pk"));
        let mut state = PhotoSearchState::new(Some("pexels"));
        assert_eq!(state.service, StockPhotoService::Pexels);
        state.set_service_configured(StockPhotoService::Pexels, true);
        state.set_query("cat");
        assert!(state.loading);
        state.load_first(&mut http, &mut client);
        assert!(state.failed);
        assert!(!state.has_more);
        assert!(!state.loading);
        state.set_service(StockPhotoService::Unsplash);
        assert!(state.photos.is_empty());
        assert!(!state.failed);
    }
}
