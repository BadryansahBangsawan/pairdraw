//! The documents of the text, board, export, code, memory and design check states: the scenes of
//! the TS reference shots, for the tests and for `--shot`.

use std::cell::RefCell;
use std::rc::Rc;

use app_collab_extras::to_js;
use pairdraw_desktop::{App, Panels, shell::Shell};
use scene_graph::types::{
    ConnectorEndpoint, ConnectorMagnet, JsString, NodePatch, StrokeCap, Vector,
};
use serde_json::json;
use slint::ComponentHandle as _;

pub struct Scene {
    pub shell: Rc<RefCell<Shell>>,
    pub app: Rc<RefCell<App>>,
    pub window: Rc<pairdraw_desktop::MainWindow>,
}

impl Scene {
    /// The document that is open.
    pub fn open() -> Result<Self, String> {
        Ok(Self {
            shell: pairdraw_desktop::headless_shell().ok_or("no shell")?,
            app: pairdraw_desktop::headless_app().ok_or("no document")?,
            window: pairdraw_desktop::headless_window().ok_or("no window")?,
        })
    }

    /// A layer with these fields, in `parent` or on the page.
    pub fn add(
        &self,
        kind: &str,
        parent: Option<&JsString>,
        fields: &serde_json::Value,
    ) -> Result<JsString, String> {
        let patch = patch(fields)?;
        let mut app = self.app.borrow_mut();
        let page = app.page_id.clone();
        let App {
            document, editor, ..
        } = &mut *app;
        let graph = document.graph_mut();
        let id = graph.create_node(kind, parent.unwrap_or(&page), &patch)?;
        // The panels follow the undo history.
        let label = JsString::from("Add layer");
        editor.update_node_with_undo(graph, &id, &patch, label)?;
        Ok(id)
    }

    /// A square with text, as its tool draws it.
    pub fn shape(&self) -> Result<JsString, String> {
        let id = {
            let mut app = self.app.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let graph = document.graph_mut();
            editor.create_shape(
                graph,
                "SHAPE_WITH_TEXT",
                460.0,
                180.0,
                208.0,
                208.0,
                None,
                None,
            )?
        };
        self.select(vec![id.clone()]);
        Ok(id)
    }

    /// An elbowed line between two points of the page, with an arrow at its end.
    pub fn connector(&self) -> Result<JsString, String> {
        let point = |x, y| ConnectorEndpoint {
            magnet: ConnectorMagnet::None,
            node_id: None,
            position: Vector { x, y },
        };
        let id = {
            let mut app = self.app.borrow_mut();
            let page = app.page_id.clone();
            app.document.graph_mut().create_connector(
                &page,
                point(520.0, 200.0),
                point(700.0, 400.0),
                None,
                Some(StrokeCap::None),
                Some(StrokeCap::ArrowLines),
                None,
                NodePatch::default(),
            )?
        };
        self.select(vec![id.clone()]);
        Ok(id)
    }

    /// Selects the layers and shows them in the Design panel.
    pub fn select(&self, ids: Vec<JsString>) {
        {
            let mut app = self.app.borrow_mut();
            app.editor.set_selected_ids(ids);
            app.follow_page();
        }
        self.window
            .global::<Panels>()
            .invoke_choose_view("design".into());
        self.shell.borrow_mut().refresh_panels(true);
        self.shell.borrow().refresh_u4();
    }

    pub fn text(&self, family: &str) -> Result<JsString, String> {
        let id = self.add(
            "TEXT",
            None,
            &json!({
                "name": "Title", "x": 420, "y": 160, "width": 320, "height": 40,
                "text": "Office 1234 fi fl", "fontSize": 28, "fontFamily": family,
                "fills": solid(0.1, 0.1, 0.1),
            }),
        )?;
        self.select(vec![id.clone()]);
        Ok(id)
    }

    /// A card with a pale caption, a swatch and a small button.
    pub fn card(&self) -> Result<JsString, String> {
        let card = self.add(
            "FRAME",
            None,
            &json!({
                "name": "Card", "x": 420, "y": 140, "width": 320, "height": 200,
                "fills": solid(1.0, 1.0, 1.0), "cornerRadius": 12,
            }),
        )?;
        self.add(
            "TEXT",
            Some(&card),
            &json!({
                "name": "Caption", "x": 24, "y": 24, "width": 200, "height": 24,
                "text": "Pale caption", "fontSize": 16, "fills": solid(0.82, 0.82, 0.82),
            }),
        )?;
        self.add(
            "RECTANGLE",
            Some(&card),
            &json!({
                "name": "Swatch", "x": 24, "y": 80, "width": 96, "height": 64,
                "fills": solid(0.23, 0.51, 0.96),
            }),
        )?;
        self.add(
            "FRAME",
            Some(&card),
            &json!({
                "name": "Close button", "x": 260, "y": 20, "width": 24, "height": 20,
                "fills": solid(1.0, 1.0, 1.0),
            }),
        )?;
        self.select(vec![card.clone()]);
        Ok(card)
    }

    /// A memory with some of every kind of value.
    pub fn memory(&self) -> Result<(), String> {
        let group = |system: bool, values: serde_json::Value, enforce: &str| json!({ "fromSystem": system, "values": values, "enforce": enforce });
        let memory = json!({
            "version": 1,
            "colors": group(true, json!(["#2563EB", "#F97316"]), "refuse"),
            "fonts": group(false, json!(["Inter"]), "refuse"),
            "fontSizes": group(false, json!([12, 14, 16, 24]), "warn"),
            "spacing": group(false, json!([4, 8, 16]), "warn"),
            "radius": group(false, json!([8, 12]), "warn"),
            "decisions": [],
            "examples": [],
        });
        let mut app = self.app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        editor.set_design_memory(document.graph_mut(), Some(to_js(&memory)), None)?;
        drop(app);
        self.shell.borrow().refresh_u4();
        Ok(())
    }
}

/// The fields of a layer from their document form.
pub fn patch(fields: &serde_json::Value) -> Result<NodePatch, String> {
    let units: Vec<u16> = json!({ "p": fields }).to_string().encode_utf16().collect();
    match js_json::parse(&units) {
        Some(js_json::Json::Obj(ref entries)) => sg_script::read::node_fields(entries, "p"),
        _ => Err("not an object".to_owned()),
    }
}

pub fn solid(r: f64, g: f64, b: f64) -> serde_json::Value {
    json!([{
        "type": "SOLID", "color": { "r": r, "g": g, "b": b, "a": 1 }, "opacity": 1, "visible": true,
    }])
}
