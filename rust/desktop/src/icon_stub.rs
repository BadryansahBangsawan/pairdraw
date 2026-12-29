//! The icon services as fixed local replies, for the `icon-*` shots and `tests/icons.rs`: the same
//! sets, names and shapes as the recorder of the TS shots answers with.

use std::sync::{Arc, Mutex};

use desktop_media::http::{
    BodyError, HttpClient, HttpError, HttpRequest, RawResponse, ResponseBody,
};
use pairdraw_mcp_host::HttpClientSource;
use serde_json::{Map, Value, json};

const FONT: &[u8] =
    include_bytes!("../../../tests/fixtures/fonts/MaterialSymbolsRounded-home-dark_mode.ttf");
const SHAPES: [&str; 8] = [
    "<path d=\"M3 11 12 3l9 8v10h-6v-6H9v6H3z\"/>",
    "<circle cx=\"12\" cy=\"12\" r=\"9\"/>",
    "<path d=\"M12 21 3 12a5 5 0 0 1 9-5 5 5 0 0 1 9 5z\"/>",
    "<path d=\"M4 4h16v16H4z\"/>",
    "<path d=\"M12 2l3 7h7l-6 5 2 8-6-5-6 5 2-8-6-5h7z\"/>",
    "<path d=\"M12 3 22 20H2z\"/>",
    "<path d=\"M12 3a9 9 0 1 0 9 9h-9z\"/>",
    "<path d=\"M3 6h18M3 12h18M3 18h18\"/>",
];
const NAMES: &str = "home heart star circle square triangle menu user settings search bell mail camera image folder file lock unlock eye trash edit plus minus check x arrow-up arrow-down arrow-left arrow-right calendar clock map pin phone globe link cloud sun moon zap flag bookmark tag gift shopping-cart credit-card music video mic volume play pause stop download upload share copy save printer";

/// The font is in Git LFS: a checkout without it has a few lines that name it.
pub fn font_is_missing() -> bool {
    FONT.starts_with(b"version https://git-lfs")
}

/// How the services answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ok,
    /// Searches and sets fail with a server error.
    Failed,
    /// Nothing matches.
    Empty,
    /// A first set with long names.
    Long,
    /// No search is answered.
    Loading,
    /// No set serves an icon any more.
    Gone,
}

#[derive(Clone)]
pub struct IconStub {
    pub mode: Arc<Mutex<Mode>>,
    /// Every address asked for, in order.
    pub asked: Arc<Mutex<Vec<String>>>,
}

struct Body(Vec<u8>);

impl ResponseBody for Body {
    fn read_bounded(&mut self, max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        if self.0.len() > max_bytes {
            return Err(BodyError::TooLarge);
        }
        Ok(std::mem::take(&mut self.0))
    }
}

fn names(prefix: &str) -> Vec<String> {
    if prefix == "long-set" {
        return (1..=24)
            .map(|at| format!("an-extremely-long-icon-name-that-never-fits-in-one-line-{at:02}"))
            .collect();
    }
    NAMES.split(' ').map(str::to_owned).collect()
}

fn sets(mode: Mode) -> Map<String, Value> {
    let mut sets = Map::new();
    let mut add = |prefix: &str, name: &str, total: usize, category: &str, license: &str| {
        sets.insert(
            prefix.to_owned(),
            json!({ "name": name, "total": total, "category": category, "license": { "title": license } }),
        );
    };
    if mode == Mode::Long {
        add(
            "long-set",
            "A Very Long Icon Set Name That Does Not Fit In The Picker Footer Or The Field",
            24,
            "A Category With A Very Long Name As Well",
            "Creative Commons Attribution 4.0 International",
        );
    }
    add("lucide", "Lucide", names("lucide").len(), "UI 24px", "ISC");
    add(
        "mdi",
        "Material Design Icons",
        7447,
        "Material",
        "Apache 2.0",
    );
    add("tabler", "Tabler Icons", 5900, "UI 24px", "MIT");
    add("ph", "Phosphor", 9072, "UI Multiple Sizes", "MIT");
    sets
}

/// The parameter `key` of an address, decoded as far as these addresses need.
fn parameter(url: &str, key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| value.replace("%2C", ",").replace(['+'], " "))
    })
}

impl IconStub {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode: Arc::new(Mutex::new(mode)),
            asked: Arc::default(),
        }
    }

    fn answer(&self, url: &str) -> (u16, &'static str, Vec<u8>) {
        let mode = self.mode.lock().map_or(Mode::Ok, |mode| *mode);
        let json = |value: Value| (200, "application/json", value.to_string().into_bytes());
        let failed = (500, "text/plain", b"error".to_vec());
        let path = url.split('?').next().unwrap_or(url);
        if let Some(path) = path.strip_prefix("https://api.iconify.design/") {
            let prefix = parameter(url, "prefix");
            match path {
                "collections" => return json(Value::Object(sets(mode))),
                "search" if mode == Mode::Loading => loop {
                    std::thread::park();
                },
                "search" | "collection" if mode == Mode::Failed => return failed,
                "collection" => {
                    let prefix = prefix.unwrap_or_default();
                    let icons = if mode == Mode::Empty {
                        Vec::new()
                    } else {
                        names(&prefix)
                    };
                    return json(json!({ "prefix": prefix, "uncategorized": icons }));
                }
                "search" => {
                    let query = parameter(url, "query").unwrap_or_default();
                    let prefixes = prefix.map_or_else(
                        || ["lucide", "mdi", "tabler"].map(str::to_owned).to_vec(),
                        |prefix| vec![prefix],
                    );
                    let icons: Vec<String> = prefixes
                        .iter()
                        .filter(|_| mode != Mode::Empty)
                        .flat_map(|prefix| {
                            names(prefix)
                                .into_iter()
                                .filter(|name| name.contains(&query))
                                .map(move |name| format!("{prefix}:{name}"))
                        })
                        .collect();
                    let all = sets(mode);
                    let shown: Map<String, Value> = prefixes
                        .iter()
                        .map(|prefix| {
                            (prefix.clone(), all.get(prefix).cloned().unwrap_or_default())
                        })
                        .collect();
                    return json(json!({
                        "icons": icons, "total": icons.len(), "limit": 64, "collections": shown,
                    }));
                }
                _ if mode == Mode::Gone => return failed,
                _ => {
                    let Some(prefix) = path.strip_suffix(".json") else {
                        return failed;
                    };
                    let known = names(prefix);
                    let mut icons = Map::new();
                    for name in parameter(url, "icons").unwrap_or_default().split(',') {
                        if let Some(at) = known.iter().position(|known| known == name) {
                            let shape = SHAPES[at % SHAPES.len()];
                            icons.insert(name.to_owned(), json!({ "body": format!(
                                "<g fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{shape}</g>"
                            ) }));
                        }
                    }
                    return json(json!({
                        "prefix": prefix, "width": 24, "height": 24, "icons": icons,
                    }));
                }
            }
        }
        if path.ends_with(".codepoints") {
            return if mode == Mode::Failed {
                failed
            } else {
                (200, "text/plain", b"dark_mode e51c\nhome e88a\n".to_vec())
            };
        }
        if path == "https://fonts.googleapis.com/css2" {
            let css = "@font-face { src: url(https://fonts.gstatic.com/s/test/material.ttf) format('woff2'); }";
            return (200, "text/css", css.as_bytes().to_vec());
        }
        if path == "https://fonts.gstatic.com/s/test/material.ttf" {
            return (200, "font/ttf", FONT.to_vec());
        }
        (404, "text/plain", Vec::new())
    }
}

impl HttpClient for IconStub {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push(request.url.clone());
        }
        let (status, content_type, body) = self.answer(&request.url);
        Ok(RawResponse {
            status,
            status_text: String::new(),
            url: request.url.clone(),
            headers: vec![("content-type".to_owned(), content_type.to_owned())],
            body: Box::new(Body(body)),
        })
    }
}

impl HttpClientSource for IconStub {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(self.clone())
    }
}
