//! What the viewer makes of a file: `look <file> svg` writes its first page, `look <file>` its layers.
use site_viewer::document::Document;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: look <file> [svg]")?;
    let kind = path.rsplit('.').next().unwrap_or("fig").to_owned();
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut doc = Document::open(&kind, &bytes)?;
    let page = doc.pages().first().ok_or("no page")?.0.clone();
    if args.next().is_some() {
        print!("{}", doc.page_svg(&page)?);
    } else {
        println!("{:#}", doc.page(&page)?);
    }
    Ok(())
}
