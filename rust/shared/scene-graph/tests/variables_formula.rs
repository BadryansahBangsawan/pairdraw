//! Formula variables (`scene_graph::scene::variables::formula`) against `variables/formula/`:
//! parsing a source into a stored value, resolving it through the graph, and the parser's and
//! evaluator's errors. Expected values were checked with the TS graph under node
//! (`rust/parity/scene-graph/variables/formulas.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::variables::formula::tree::Literal;
use scene_graph::scene::variables::{VarType, VarValue};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::JsString;

fn counter() -> IdGen {
    let mut n = 0;
    Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }))
}

fn id(text: &str) -> JsString {
    JsString::from(text)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Collection 0:3 (mode 0:4) with size 0:5 = 10, gap 0:6 = 2.5 and total 0:7 = 0.
fn graph() -> Graph {
    let mut g = Graph::new(counter()).unwrap_or_else(|e| panic!("{e}"));
    g.drain();
    let c = g
        .create_collection(id("C"))
        .unwrap_or_else(|e| panic!("{e}"));
    for (name, value) in [("size", 10.0), ("gap", 2.5), ("total", 0.0)] {
        g.create_variable(
            id(name),
            VarType::Float,
            c.clone(),
            Some(VarValue::Num(value)),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
    g
}

fn parse(g: &Graph, source: &str) -> Result<(VarValue, Literal), String> {
    g.parse_variable_formula(&id("0:7"), &id("0:4"), &units(source))
}

#[test]
fn a_formula_resolves_through_its_references() {
    let mut g = graph();
    let (value, resolved) = parse(&g, "{size} + gap * 2").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(resolved, Literal::Num(15.0));
    assert!(matches!(value, VarValue::Formula { .. }));
    g.update_variable(&id("0:7"), |v| {
        v.values_by_mode.insert(id("0:4"), value);
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        g.resolve_variable(&id("0:7"), None, None),
        Some(VarValue::Num(15.0))
    );
    assert_eq!(
        g.format_variable_formula(
            g.vars()
                .variables()
                .get(&id("0:7"))
                .and_then(|v| v.values_by_mode.get("0:4"))
                .unwrap_or_else(|| panic!("value")),
            None,
            None
        )
        .map(|text| String::from_utf16_lossy(&text)),
        Ok("{size} + {gap} * 2".into())
    );
}

#[test]
fn a_literal_source_stays_a_literal() {
    let g = graph();
    assert_eq!(parse(&g, "-5").map(|(v, _)| v), Ok(VarValue::Num(-5.0)));
}

#[test]
fn parser_and_evaluator_errors_name_the_problem() {
    let g = graph();
    for (source, error) in [
        ("", "VariableFormulaError: Enter a value or formula"),
        ("@", "VariableFormulaError: Unexpected @"),
        ("(1", "VariableFormulaError: Missing )"),
        ("1 +", "VariableFormulaError: The formula ends too early"),
        (
            "1 < 2 < 3",
            "VariableFormulaError: Join comparisons with and or or",
        ),
        ("if(true, 1)", "VariableFormulaError: if() takes 3 values"),
        ("1 / 0", "VariableFormulaError: Cannot divide by zero"),
        (
            "1e400 + 1",
            "VariableFormulaError: Formula result must be finite",
        ),
        ("nosuch", "VariableFormulaError: No variable named nosuch"),
        (
            "\"text\"",
            "VariableFormulaError: This gives text, but total holds a number",
        ),
        (
            "total + 1",
            "VariableResolutionError: Circular variable reference",
        ),
    ] {
        assert_eq!(
            parse(&g, source).map(|_| ()),
            Err(error.to_owned()),
            "{source}"
        );
    }
}
