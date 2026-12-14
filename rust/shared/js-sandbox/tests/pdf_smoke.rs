use rquickjs::{Context, Ctx, Runtime};

#[test]
fn smoke() {
    let runtime = Runtime::new().unwrap();
    let context = Context::full(&runtime).unwrap();
    context.with(|ctx: Ctx| {
        for probe in [
            "var R = Date; class P extends R { constructor(...a) { super(...(a.length===0?[1767323045000]:a)) } getY() { return this.getTime() } }; new P().getTime()",
            "new (class P extends Date { constructor(...a){ super(...(a.length===0?[1767323045000]:a)) } })().getTime()",
            "new (class P extends Date { constructor(...a){ super(a.length===0?1767323045000:a[0]) } })().getUTCFullYear()",
            "var R = Date; var d = new R(1767323045000); d.getUTCFullYear().toString()",
            "var R = Date; R.prototype.getUTCFullYear.call(new R(1767323045000)).toString()",
        ] {
            match ctx.eval::<rquickjs::Value, _>(probe) {
                Ok(value) => println!("{probe} => {value:?}"),
                Err(error) => println!("{probe} ERR {error}"),
            }
        }
    });
}
