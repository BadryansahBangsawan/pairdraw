//! Syntax tree for the XPath 3.1 evaluator `query_nodes` runs over the scene graph.

/// A resolved name: `ns` is the namespace URI, `None` for no namespace (as this document model
/// has: every element and attribute has `namespaceURI: null`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct QName {
    pub ns: Option<String>,
    pub prefix: String,
    pub local: String,
}

impl QName {
    pub fn in_ns(ns: &str, local: &str) -> Self {
        QName {
            ns: Some(ns.to_owned()),
            prefix: String::new(),
            local: local.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    Child,
    Descendant,
    Attribute,
    Self_,
    DescendantOrSelf,
    FollowingSibling,
    Following,
    Parent,
    Ancestor,
    PrecedingSibling,
    Preceding,
    AncestorOrSelf,
}

impl Axis {
    pub fn principal_attribute(self) -> bool {
        self == Axis::Attribute
    }
}

/// A name test. `ns: None` with `local: Some` matches those local names in no namespace;
/// `ns: Some(uri)` only matches that URI (never here); wildcards drop the constraint.
#[derive(Clone, Debug)]
pub(crate) struct NameTest {
    pub ns: Option<String>,
    pub local: Option<String>,
    /// `*` in the namespace position (`*:local`).
    pub any_ns: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum NodeTest {
    Name(NameTest),
    AnyName,
    AnyKind,
    Document,
    Element(Option<NameTest>),
    Attribute(Option<NameTest>),
    Text,
    Comment,
    ProcessingInstruction,
    SchemaElement,
    SchemaAttribute,
}

#[derive(Clone, Debug)]
pub(crate) enum StepKind {
    Axis(Axis, NodeTest),
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub kind: StepKind,
    pub predicates: Vec<Expr>,
}

#[derive(Clone, Debug)]
pub(crate) enum PathStart {
    Root,
    Context,
}

#[derive(Clone, Debug)]
pub(crate) enum Lit {
    Integer(f64),
    Decimal(f64),
    Double(f64),
    Str(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinOp {
    Or,
    And,
    General(&'static str),
    Value(&'static str),
    NodeCompare(&'static str),
    Arith(&'static str),
    Union,
    Intersect,
    Except,
    Range,
    Concat,
    SimpleMap,
}

#[derive(Clone, Debug)]
pub(crate) enum LookupKey {
    Name(String),
    Number(f64),
    Expr(Box<Expr>),
    Wildcard,
}

#[derive(Clone, Debug)]
pub(crate) struct VarBind {
    pub name: String,
    pub expr: Expr,
}

#[derive(Clone, Debug)]
pub(crate) struct Param {
    pub name: String,
    pub ty: Option<SeqType>,
}

#[derive(Clone, Debug)]
pub(crate) enum Expr {
    /// A comma sequence.
    Sequence(Vec<Expr>),
    Lit(Lit),
    Var(String),
    ContextItem,
    Path {
        start: PathStart,
        steps: Vec<Step>,
    },
    Filter {
        base: Box<Expr>,
        predicates: Vec<Expr>,
    },
    Call {
        name: QName,
        args: Vec<Expr>,
    },
    DynamicCall {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    NamedFunctionRef {
        name: QName,
        arity: usize,
    },
    InlineFunction {
        params: Vec<Param>,
        body: Box<Expr>,
        arity: usize,
    },
    Unary {
        minus: bool,
        operand: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    If {
        condition: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
    /// XQuery `switch`: each `(case operands, return expression)` in order, then a default.
    Switch {
        operand: Box<Expr>,
        cases: Vec<(Vec<Expr>, Expr)>,
        default: Box<Expr>,
    },
    For {
        binds: Vec<VarBind>,
        body: Box<Expr>,
    },
    Let {
        binds: Vec<VarBind>,
        body: Box<Expr>,
    },
    Quantified {
        every: bool,
        binds: Vec<VarBind>,
        body: Box<Expr>,
    },
    MapConstructor(Vec<(Expr, Expr)>),
    ArraySquare(Vec<Expr>),
    ArrayCurly(Vec<Expr>),
    Lookup {
        base: Box<Expr>,
        key: LookupKey,
    },
    Arrow {
        left: Box<Expr>,
        name: QName,
        args: Vec<Expr>,
    },
    ArrowDynamic {
        left: Box<Expr>,
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    InstanceOf {
        expr: Box<Expr>,
        ty: SeqType,
    },
    Cast {
        expr: Box<Expr>,
        ty: SingleType,
    },
    Castable {
        expr: Box<Expr>,
        ty: SingleType,
    },
    /// A node constructor (`element x {}`), which needs a DOM the facade lacks.
    NodeConstructor(String),
}

#[derive(Clone, Debug)]
pub(crate) struct SingleType {
    /// The local name of the xs type.
    pub local: String,
    pub optional: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Occur {
    One,
    Optional,
    ZeroOrMore,
    OneOrMore,
}

#[derive(Clone, Debug)]
pub(crate) enum ItemType {
    AnyItem,
    Atomic(String),
    Node(NodeTest),
    Map,
    Array,
    Function(Option<usize>),
}

#[derive(Clone, Debug)]
pub(crate) struct SeqType {
    pub item: ItemType,
    pub occurs: Occur,
}
