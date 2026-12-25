//! What the viewer makes of the repository's own files.
use site_viewer::document::Document;

fn open(name: &str) -> (Document, String) {
    let path = format!("{}/../parity/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let kind = name.rsplit('.').next().expect("an ending");
    let doc = Document::open(kind, &std::fs::read(path).expect("a fixture")).expect("opens");
    let page = doc.pages()[0].0.clone();
    (doc, page)
}

#[test]
fn a_saved_text_is_drawn_from_its_own_outlines() {
    let (mut doc, page) = open("circle-text.fig");
    // The file names Lobster, but carries its letters: nothing is missing.
    assert_eq!(
        doc.page(&page).expect("a page")["missing"],
        serde_json::json!([])
    );
    let svg = doc.page_svg(&page).expect("a picture");
    // The first point of the text's first letter, as the file saves it.
    assert!(svg.contains("M77 222.67Q"), "the text is not there");
    // Its white outside stroke lies behind the black letters, not over them.
    let (last, stroke) = (svg.rfind("M77 222.67Q"), svg.rfind("stroke-width=\"4\""));
    assert!(stroke < last, "the stroke covers the letters");
    // A path must start with a move; browsers draw nothing of one that does not.
    assert!(!svg.contains("d=\"Z"), "a path starts with a close");
}

#[test]
fn letters_the_face_lacks_stay_one_run_without_a_box() {
    let (mut doc, page) = open("pen-variables.pen");
    let svg = doc.page_svg(&page).expect("a picture");
    assert!(svg.contains(">مرحبا بالعالم</text>"), "{svg}");
    // The only boxes are the three blue frames.
    assert_eq!(svg.matches("<rect").count(), svg.matches("#4094D0").count());
}

#[test]
fn a_chosen_layer_gives_its_colour_corners_and_css() {
    let pen = r##"{"version":"2.6","children":[{"type":"frame","id":"a","name":"Add to bag","width":214,"height":52,"cornerRadius":20,"fill":"#C98A4B","stroke":{"thickness":2,"fill":"#1F3D2E80"},"layout":"horizontal","gap":8,"padding":[12,20]}]}"##;
    let mut doc = Document::open("pen", pen.as_bytes()).expect("opens");
    let page = doc.pages()[0].0.clone();
    let id = doc.page(&page).expect("a page")["layers"][0]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    let layer = doc.inspect(&id).expect("details");
    assert_eq!(layer["name"], "Add to bag");
    assert_eq!(layer["color"]["hex"], "C98A4B");
    assert_eq!(layer["corners"], "20");
    assert_eq!(
        layer["css"],
        "width: 214px;\nheight: 52px;\ndisplay: flex;\nalign-items: flex-start;\ngap: 8px;\n\
         padding: 12px 20px 12px 20px;\nbackground: #c98a4b;\nborder-radius: 20px;\n\
         border: 2px solid rgb(31 61 46 / 0.5);"
    );
}
