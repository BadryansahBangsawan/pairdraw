//! The document of slice U14's TS reference shots (`ts-u14.mjs`), for its shots and its tests:
//! a button with a text, a boolean and a swap property, a card with a nested button and a
//! slot, a set of variants, and instances of each.

use std::collections::HashMap;

use pairdraw_desktop::App;
use scene_graph::types::{JsString, decode_node_patch};

pub type Ids = HashMap<String, JsString>;

fn solid(r: f64, g: f64, b: f64) -> String {
    format!(
        r#"[{{"type":"SOLID","color":{{"r":{r},"g":{g},"b":{b},"a":1}},"opacity":1,"visible":true}}]"#
    )
}

pub struct Scene<'a> {
    pub app: &'a mut App,
    pub ids: Ids,
}

impl Scene<'_> {
    pub fn id(&self, name: &str) -> Result<JsString, String> {
        if name == "page" {
            return Ok(self.app.page_id.clone());
        }
        self.ids
            .get(name)
            .cloned()
            .ok_or_else(|| format!("no layer {name:?} in the scene"))
    }

    pub fn update(&mut self, name: &str, props: &str) -> Result<(), String> {
        let id = self.id(name)?;
        let patch = decode_node_patch(&format!("{{{props}}}"))?;
        self.app.document.graph_mut().update_node(&id, patch)?;
        Ok(())
    }

    fn make(&mut self, name: &str, kind: &str, parent: &str, props: &str) -> Result<(), String> {
        let parent = self.id(parent)?;
        let patch = decode_node_patch(&format!(r#"{{"name":"{name}",{props}}}"#))?;
        let id = self
            .app
            .document
            .graph_mut()
            .create_node(kind, &parent, &patch)?;
        self.ids.insert(name.to_owned(), id);
        Ok(())
    }

    fn place(&mut self, name: &str, of: &str, parent: &str, x: f64, y: f64) -> Result<(), String> {
        let (component, parent) = (self.id(of)?, self.id(parent)?);
        let patch = decode_node_patch(&format!(r#"{{"name":"{name}","x":{x},"y":{y}}}"#))?;
        let id = self
            .app
            .document
            .graph_mut()
            .create_instance(&component, &parent, &patch)?
            .ok_or_else(|| format!("no instance of {of}"))?;
        self.ids.insert(name.to_owned(), id);
        Ok(())
    }

    fn icon(&mut self, name: &str, x: f64, fills: &str) -> Result<(), String> {
        self.make(
            name,
            "COMPONENT",
            "page",
            &format!(r#""x":{x},"y":40,"width":24,"height":24"#),
        )?;
        self.make(
            &format!("{name} Shape"),
            "ELLIPSE",
            name,
            &format!(r#""width":24,"height":24,"fills":{fills}"#),
        )
    }

    /// The component properties scene.
    pub fn components(app: &mut App) -> Result<Scene<'_>, String> {
        let mut s = Scene {
            app,
            ids: Ids::new(),
        };
        s.icon("Icon Star", 420.0, &solid(1.0, 0.75, 0.1))?;
        s.icon("Icon Heart", 460.0, &solid(0.9, 0.2, 0.3))?;
        s.make(
            "Button",
            "COMPONENT",
            "page",
            &format!(
                r#""x":420,"y":100,"width":200,"height":48,"cornerRadius":8,"fills":{}"#,
                solid(0.15, 0.4, 0.95)
            ),
        )?;
        s.place("Icon", "Icon Star", "Button", 12.0, 12.0)?;
        s.make(
            "Label",
            "TEXT",
            "Button",
            &format!(
                r#""x":48,"y":14,"width":100,"height":20,"text":"Button","fontSize":14,"fills":{}"#,
                solid(1.0, 1.0, 1.0)
            ),
        )?;
        s.make(
            "Badge",
            "RECTANGLE",
            "Button",
            &format!(
                r#""x":168,"y":16,"width":16,"height":16,"cornerRadius":8,"fills":{}"#,
                solid(1.0, 0.4, 0.2)
            ),
        )?;
        s.make(
            "Spare",
            "TEXT",
            "Button",
            &format!(
                r#""x":150,"y":28,"width":40,"height":16,"text":"new","fontSize":11,"fills":{}"#,
                solid(1.0, 1.0, 1.0)
            ),
        )?;
        let (star, heart) = (s.id("Icon Star")?.spelled(), s.id("Icon Heart")?.spelled());
        s.update(
            "Button",
            &format!(
                r#""componentPropertyDefinitions":[
                {{"id":"1:1","name":"Caption","type":"TEXT","defaultValue":"Button"}},
                {{"id":"1:2","name":"Show badge","type":"BOOLEAN","defaultValue":"true"}},
                {{"id":"1:3","name":"Icon","type":"INSTANCE_SWAP","defaultValue":"{star}","preferredValues":["{star}","{heart}"]}}]"#
            ),
        )?;
        for (name, property, field) in [
            ("Label", "1:1", "TEXT"),
            ("Badge", "1:2", "VISIBLE"),
            ("Icon", "1:3", "INSTANCE_SWAP"),
        ] {
            s.update(
                name,
                &format!(
                    r#""componentPropertyReferences":[{{"propertyId":"{property}","field":"{field}"}}]"#
                ),
            )?;
        }
        s.make(
            "Card",
            "COMPONENT",
            "page",
            &format!(
                r#""x":420,"y":200,"width":240,"height":200,"fills":{}"#,
                solid(0.95, 0.95, 0.96)
            ),
        )?;
        s.place("Action", "Button", "Card", 20.0, 20.0)?;
        s.make(
            "Content",
            "FRAME",
            "Card",
            &format!(
                r#""x":20,"y":90,"width":200,"height":90,"layoutMode":"VERTICAL","itemSpacing":8,"fills":{}"#,
                solid(1.0, 1.0, 1.0)
            ),
        )?;
        s.place("Button copy", "Button", "page", 680.0, 100.0)?;
        s.chips()?;
        s.app.dirty = true;
        Ok(s)
    }

    fn chips(&mut self) -> Result<(), String> {
        self.make(
            "Chip",
            "COMPONENT_SET",
            "page",
            r#""x":420,"y":440,"width":320,"height":130,"componentPropertyDefinitions":[
            {"id":"2:1","name":"Type","type":"VARIANT","defaultValue":"Primary","variantOptions":["Primary","Secondary"]},
            {"id":"2:2","name":"Size","type":"VARIANT","defaultValue":"Small","variantOptions":["Small","Large"]}]"#,
        )?;
        for (type_, size, x, y) in [
            ("Primary", "Small", 20, 20),
            ("Primary", "Large", 120, 20),
            ("Secondary", "Small", 20, 70),
        ] {
            let width = if size == "Small" { 64 } else { 96 };
            let fills = if type_ == "Primary" {
                solid(0.2, 0.7, 0.45)
            } else {
                solid(0.6, 0.6, 0.65)
            };
            self.make(
                &format!("Type={type_}, Size={size}"),
                "COMPONENT",
                "Chip",
                &format!(
                    r#""x":{x},"y":{y},"width":{width},"height":28,"cornerRadius":14,"fills":{fills},"componentPropertyValues":{{"Type":"{type_}","Size":"{size}"}}"#
                ),
            )?;
        }
        self.place(
            "Chip copy",
            "Type=Primary, Size=Small",
            "page",
            780.0,
            460.0,
        )
    }

    /// A slot on the card that takes one or two layers, and an instance of the card.
    pub fn slot(&mut self, expose: bool) -> Result<JsString, String> {
        let content = self.id("Content")?;
        let App {
            document, editor, ..
        } = &mut *self.app;
        let slot = editor
            .convert_to_slot(document.graph_mut(), &content)?
            .ok_or("no slot")?;
        let (star, heart) = (
            self.id("Icon Star")?.spelled(),
            self.id("Icon Heart")?.spelled(),
        );
        self.update(
            "Card",
            &format!(
                r#""componentPropertyDefinitions":[{{"id":"{}","name":"Content","type":"SLOT","defaultValue":"","preferredValues":["{star}","{heart}"],
                "slotSettings":{{"minChildren":1,"maxChildren":2,"allowPreferredValuesOnly":false,"displayEmptyByDefault":false,"stretchChildOnInsert":false}}}}]"#,
                slot.spelled()
            ),
        )?;
        if expose {
            self.update("Action", r#""isExposedInstance":true"#)?;
        }
        self.place("Card copy", "Card", "page", 720.0, 200.0)?;
        Ok(slot)
    }

    /// Two sets without a behaviour: a switch and a button.
    pub fn behaviours(app: &mut App) -> Result<Scene<'_>, String> {
        let mut s = Scene {
            app,
            ids: Ids::new(),
        };
        for (name, property, values, y) in [
            ("Switch", "State", &["Off", "On"][..], 160),
            (
                "Button",
                "Interaction",
                &["Default", "Hover", "Pressed", "Focus", "Disabled"][..],
                300,
            ),
        ] {
            let options = values
                .iter()
                .map(|value| format!("\"{value}\""))
                .collect::<Vec<_>>()
                .join(",");
            s.make(
                name,
                "COMPONENT_SET",
                "page",
                &format!(
                    r#""x":420,"y":{y},"width":520,"height":80,"componentPropertyDefinitions":[{{"id":"{name}-p","name":"{property}","type":"VARIANT","defaultValue":"{}","variantOptions":[{options}]}}]"#,
                    values[0]
                ),
            )?;
            for (index, value) in (0_u8..).zip(values) {
                let step = f64::from(index);
                s.make(
                    &format!("{property}={value}"),
                    "COMPONENT",
                    name,
                    &format!(
                        r#""x":{},"y":24,"width":80,"height":32,"cornerRadius":8,"fills":{},"componentPropertyValues":{{"{property}":"{value}"}}"#,
                        20.0 + step * 100.0,
                        solid(0.2 + step * 0.15, 0.4, 0.9 - step * 0.15)
                    ),
                )?;
            }
        }
        s.app.dirty = true;
        Ok(s)
    }
}
