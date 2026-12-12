//! `flowchart/model.ts`: a Mermaid flowchart as written, before anything lays it out.

/// The way a flowchart, or a subgraph inside one, lays its nodes out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Tb,
    Bt,
    Lr,
    Rl,
}

impl Direction {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Tb => "TB",
            Direction::Bt => "BT",
            Direction::Lr => "LR",
            Direction::Rl => "RL",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Direction {
        let dir = text.trim();
        if dir.contains('<') {
            Direction::Rl
        } else if dir.contains('^') {
            Direction::Bt
        } else if dir.contains('>') {
            Direction::Lr
        } else if dir.contains('v') {
            Direction::Tb
        } else {
            match dir {
                "BT" => Direction::Bt,
                "LR" => Direction::Lr,
                "RL" => Direction::Rl,
                _ => Direction::Tb,
            }
        }
    }
}

/// A label's text; `markdown` text came in backticks and may hold `**bold**` and `*italic*`.
#[derive(Clone)]
pub struct Label {
    pub text: String,
    pub format: &'static str,
}

#[derive(Clone)]
pub struct Link {
    pub href: String,
    pub target: Option<String>,
}

#[derive(Clone)]
pub struct Node {
    pub id: String,
    pub label: Label,
    pub shape: &'static str,
    pub classes: Vec<String>,
    pub styles: Vec<String>,
    pub link: Option<Link>,
    pub tooltip: Option<String>,
}

#[derive(Clone)]
pub struct Edge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: Option<Label>,
    pub start_arrow: &'static str,
    pub end_arrow: &'static str,
    pub stroke: &'static str,
    pub length: usize,
    pub styles: Vec<String>,
}

#[derive(Clone)]
pub struct Subgraph {
    pub id: String,
    pub title: Label,
    pub members: Vec<String>,
    pub direction: Option<Direction>,
    pub classes: Vec<String>,
    pub styles: Vec<String>,
}

/// A Mermaid flowchart (`flowchart` or `graph`) as written, before anything lays it out.
pub struct Flowchart {
    pub direction: Direction,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub subgraphs: Vec<Subgraph>,
    /// `classDef` declarations by class name, in declaration order.
    pub class_defs: Vec<(String, Vec<String>)>,
    pub title: Option<String>,
    pub accessible_title: Option<String>,
    pub accessible_description: Option<String>,
}
