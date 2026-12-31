//! Every Design JSX example of the authoring reference agents read (`read_skill`) goes through
//! `render`: JSX in; layers, collections, modes, variables and bindings out.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallRequest, ToolHost};
use serde_json::{Value, json};

const REFERENCE: &str = include_str!("../../../../skills/pairdraw/references/design-authoring.md");

async fn tool(host: &EditorSessionHost, name: &str, args: Value) -> Result<Value, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let request = ToolCallRequest {
        command: "tool".to_owned(),
        args: json!({"name": name, "args": args}),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    host.dispatch(request, tx);
    let reply = rx.await.expect("host answers");
    if reply.ok {
        Ok(reply.result.unwrap_or_default())
    } else {
        Err(reply.error.unwrap_or_default())
    }
}

async fn render(host: &EditorSessionHost, jsx: &str) -> Value {
    let reply = tool(host, "render", json!({ "jsx": jsx })).await;
    let reply = reply.unwrap_or_else(|error| panic!("{error}\nin: {jsx}"));
    assert!(reply["id"].is_string(), "{reply}\nin: {jsx}");
    reply
}

async fn layer(host: &EditorSessionHost, id: &Value) -> Value {
    tool(host, "get_node", json!({ "id": id }))
        .await
        .expect("get_node")
}

/// The app installs a random source before it opens a document; component property ids need it.
fn random_ids() {
    static NEXT: AtomicU8 = AtomicU8::new(1);
    scene_graph::scene::uuid::use_random_uuids(|| [NEXT.fetch_add(1, Ordering::Relaxed); 16]);
}

fn session() -> EditorSessionHost {
    random_ids();
    CachedEditorRunner::new()
        .start_session(None)
        .expect("session")
}

/// The fenced JSX blocks of the reference.
fn blocks() -> Vec<String> {
    let mut found = Vec::new();
    let mut open: Option<String> = None;
    for line in REFERENCE.lines() {
        match &mut open {
            Some(_) if line == "```" => found.extend(open.take()),
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
            None if matches!(line, "```jsx" | "```tsx") => open = Some(String::new()),
            None => {}
        }
    }
    found
}

/// The elements the reference writes inside a sentence.
fn inline() -> Vec<&'static str> {
    REFERENCE
        .lines()
        .filter(|line| !line.starts_with("```"))
        .flat_map(|line| line.split('`').skip(1).step_by(2))
        .filter(|span| span.starts_with('<'))
        .collect()
}

/// The collection called `name` and its variables by name.
async fn collection(host: &EditorSessionHost, name: &str) -> (Value, Vec<Value>) {
    let collections = tool(host, "variables", json!({"action": "list_collections"}))
        .await
        .expect("collections");
    let named: Vec<&Value> = collections["collections"]
        .as_array()
        .expect("array")
        .iter()
        .filter(|item| item["name"] == name)
        .collect();
    assert_eq!(named.len(), 1, "{name} in {collections}");
    let variables = tool(host, "variables", json!({"action": "list"}))
        .await
        .expect("variables");
    let variables = variables["variables"]
        .as_array()
        .expect("array")
        .iter()
        .filter(|item| item["collectionId"] == named[0]["id"])
        .cloned()
        .collect();
    (named[0].clone(), variables)
}

fn id_of(variables: &[Value], name: &str) -> Value {
    variables
        .iter()
        .find(|item| item["name"] == name)
        .unwrap_or_else(|| panic!("variable {name}"))["id"]
        .clone()
}

/// "Create the named variables before running a variable-bound example."
async fn number_variables(host: &EditorSessionHost, collection: &str, values: &[(&str, u32)]) {
    let made = tool(
        host,
        "variables",
        json!({"action": "create_collection", "name": collection}),
    )
    .await
    .expect("collection");
    for (name, value) in values {
        tool(
            host,
            "variables",
            json!({"action": "create", "name": name, "type": "FLOAT",
                   "collection_id": made["id"], "value": value.to_string()}),
        )
        .await
        .expect("variable");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_theme_example_makes_its_collection_modes_and_bound_paints() {
    let example = blocks()
        .into_iter()
        .find(|block| block.contains("defineVars"))
        .expect("the theme example");
    let host = session();
    let frame = render(&host, &example).await;
    // Running it again changes values instead of adding collections.
    render(&host, &example).await;

    let (theme, variables) = collection(&host, "Theme").await;
    let modes: Vec<&Value> = theme["modes"].as_array().expect("modes").iter().collect();
    assert_eq!(
        modes.iter().map(|mode| &mode["name"]).collect::<Vec<_>>(),
        ["Light", "Dark"]
    );
    assert_eq!(variables.len(), 3);
    let dark = modes[1]["modeId"].as_str().expect("mode id");
    let surface = &variables[0]["valuesByMode"][dark];
    assert!(
        surface["b"]
            .as_f64()
            .is_some_and(|b| (b - 32.0 / 255.0).abs() < 1e-9),
        "{surface}"
    );

    let node = layer(&host, &frame["id"]).await;
    let bound = &node["boundVariables"];
    assert_eq!(
        bound["fills/0/color"]["variableId"],
        id_of(&variables, "Surface")
    );
    assert_eq!(
        bound["cornerRadius"]["variableId"],
        id_of(&variables, "Radius")
    );
    assert_eq!(node["cornerRadius"], 12);
    // The frame shows the Dark mode of the collection.
    let code = tool(
        &host,
        "get_code",
        json!({"format": "jsx", "id": frame["id"]}),
    )
    .await
    .expect("jsx");
    assert!(
        code["jsx"]
            .as_str()
            .is_some_and(|jsx| jsx.contains("mode={dark}")),
        "{code}"
    );
    let text = layer(&host, &frame["children"][0]).await;
    assert_eq!(
        text["boundVariables"]["fills/0/color"]["variableId"],
        id_of(&variables, "Ink")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_fenced_example_renders() {
    let host = session();
    number_variables(&host, "Space", &[("Space/small", 8), ("Space/medium", 16)]).await;
    number_variables(
        &host,
        "Type",
        &[
            ("Type/body", 12),
            ("Type/body-leading", 18),
            ("Type/body-tracking", 1),
        ],
    )
    .await;
    let blocks = blocks();
    assert!(blocks.len() >= 6, "{}", blocks.len());
    for block in &blocks {
        let frame = render(&host, block).await;
        if block.contains("Bound note") {
            let node = layer(&host, &frame["id"]).await;
            assert_eq!(
                node["boundVariables"]["itemSpacing"]["variableName"],
                "Space/small"
            );
        }
    }
}

/// The variables, modes and handles the sentences of "Variables and components" name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_variable_sentences_hold() {
    let host = session();
    let first = render(
        &host,
        "const palette = defineVars('Palette', { 'Gray/900': '#111111' })
         const theme = defineVars('Theme', { Page: '#FFFFFF', Line: palette['Gray/900'], Radius: 12 }, { mode: 'Light' })
         const dark = defineMode(theme, 'Dark', { Page: '#111111' })
         return <Frame mode={dark} bg={theme.Page} stroke={theme.Line} rounded={theme.Radius} />",
    )
    .await;
    let (_, palette) = collection(&host, "Palette").await;
    let (theme, variables) = collection(&host, "Theme").await;
    let light = theme["defaultModeId"].as_str().expect("mode id");
    let line = variables
        .iter()
        .find(|item| item["name"] == "Line")
        .expect("Line");
    assert_eq!(
        line["valuesByMode"][light]["aliasId"],
        id_of(&palette, "Gray/900"),
        "{line}"
    );
    let node = layer(&host, &first["id"]).await;
    assert_eq!(
        node["boundVariables"]["strokes/0/color"]["variableName"],
        "Line"
    );

    for jsx in [
        "<Frame bg={designVar('Page')} />".to_owned(),
        format!(
            "<Frame bg={{designVar('{}')}} />",
            id_of(&variables, "Page").as_str().expect("id")
        ),
        "<Frame bg={designVar('Theme', 'Line')} mode={designMode('Theme', 'Dark')} />".to_owned(),
        "<Frame mode={[designMode('Theme', 'Dark'), designMode('Palette', 'Mode 1')]} />"
            .to_owned(),
    ] {
        render(&host, &jsx).await;
    }
}

/// Each element written inside a sentence, among the layers it speaks of. `<svg>` and
/// `<Frame ref={card}>` are not whole examples; the connector case writes the latter out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_inline_example_renders() {
    let host = session();
    render(
        &host,
        "const theme = defineVars('Ink', { 'Brand/Ink': '#123456' })
         return <Frame bg={theme['Brand/Ink']} />",
    )
    .await;
    render(
        &host,
        "<Frame flex=\"col\" gap={8}>
           <ComponentSet name=\"Note\">
             <Component name=\"State=Open\"><Text text={property('Message', 'Hi')} visible={property('Pinned', true)} /></Component>
             <Component name=\"State=Done\"><Text text={property('Message', 'Hi')} visible={property('Pinned', true)} /></Component>
           </ComponentSet>
           <Component name=\"Star\" w={8} h={8} />
           <ComponentSet name=\"Button\">
             <Component name=\"Variant=Primary\"><Text text={property('Label', 'Go')} /></Component>
             <Component name=\"Variant=Secondary\"><Text text={property('Label', 'Go')} /></Component>
           </ComponentSet>
           <Component name=\"Card\">
             <Text text={property('Title', 'Card')} />
             <Instance name=\"Action\" of=\"Button\" exposed />
             <Instance of={property('Icon', 'Star')} />
           </Component>
           <RadioGroup.Item name=\"Radio\" w={16} h={16} />
         </Frame>",
    )
    .await;

    let wrap = |element: &str| {
        match element {
        _ if element.starts_with("<Connector") => format!(
            "const card = ref()
             return <Frame w={{400}} h={{200}}><Frame name=\"Start\" w={{40}} h={{40}} /><Frame ref={{card}} name=\"Done\" x={{200}} w={{40}} h={{40}} />{element}<Connector from={{card}} to={{{{ x: 0, y: 100 }}}} /></Frame>"
        ),
        _ if element.starts_with("<Vector") => {
            element.replace("designVar(…)", "designVar('Brand/Ink')")
        }
        _ if element.starts_with("<Instance of=\"Card\"") => element.to_owned(),
        _ if element.starts_with("<RadioGroup.Item") => format!(
            "const radioId = 'Radio'
             return <RadioGroup.Root>{element}</RadioGroup.Root>"
        ),
        _ => element.to_owned(),
    }
    };
    let examples: Vec<&str> = inline()
        .into_iter()
        .filter(|span| !matches!(*span, "<svg>" | "<Frame ref={card}>"))
        .collect();
    assert!(examples.len() >= 8, "{examples:?}");
    for element in examples {
        render(&host, &wrap(element)).await;
    }
    render(
        &host,
        "<Instance of=\"Card\" properties={{ Action: { Variant: 'Secondary', Label: 'Save' } }} />",
    )
    .await;
}
