//! `flowchart/shapes.ts`: how a FigJam shape stands for a Mermaid one.

use scene_graph::types::ShapeWithTextType;

/// How a FigJam shape stands for a Mermaid one: its kind, and whether it is drawn upside down.
#[derive(Clone, Copy)]
pub struct FigJamShape {
    pub type_: ShapeWithTextType,
    pub flip_y: bool,
    /// Whether Mermaid draws it as wide as it is tall, as circles.
    pub round: bool,
}

const SQUARE: FigJamShape = FigJamShape {
    type_: ShapeWithTextType::Square,
    flip_y: false,
    round: false,
};
const ROUNDED: FigJamShape = FigJamShape {
    type_: ShapeWithTextType::RoundedRectangle,
    flip_y: false,
    round: false,
};
const CIRCLE: FigJamShape = FigJamShape {
    type_: ShapeWithTextType::Ellipse,
    flip_y: false,
    round: true,
};
const DATABASE: FigJamShape = FigJamShape {
    type_: ShapeWithTextType::EngDatabase,
    flip_y: false,
    round: false,
};
const DOCUMENT: FigJamShape = FigJamShape {
    type_: ShapeWithTextType::DocumentSingle,
    flip_y: false,
    round: false,
};

/// The FigJam shape each Mermaid shape becomes: the same figure where FigJam has one, else the
/// nearest, and a plain rectangle for figures FigJam has nothing like.
#[must_use]
pub fn fig_jam_shape(shape: &str) -> FigJamShape {
    match shape {
        "rect" => SQUARE,
        "rounded" | "stadium" => ROUNDED,
        "fr-rect" => FigJamShape {
            type_: ShapeWithTextType::PredefinedProcess,
            ..SQUARE
        },
        "cyl" | "lin-cyl" | "datastore" => DATABASE,
        "h-cyl" => FigJamShape {
            type_: ShapeWithTextType::EngQueue,
            ..SQUARE
        },
        "folder" => FigJamShape {
            type_: ShapeWithTextType::EngFolder,
            ..SQUARE
        },
        "circle" | "dbl-circ" | "sm-circ" | "fr-circ" | "f-circ" => CIRCLE,
        "cross-circ" => FigJamShape {
            type_: ShapeWithTextType::SummingJunction,
            round: true,
            ..SQUARE
        },
        "ellipse" => FigJamShape {
            type_: ShapeWithTextType::Ellipse,
            ..SQUARE
        },
        "diam" => FigJamShape {
            type_: ShapeWithTextType::Diamond,
            ..SQUARE
        },
        "hex" => FigJamShape {
            type_: ShapeWithTextType::Hexagon,
            ..SQUARE
        },
        "lean-r" => FigJamShape {
            type_: ShapeWithTextType::ParallelogramRight,
            ..SQUARE
        },
        "lean-l" => FigJamShape {
            type_: ShapeWithTextType::ParallelogramLeft,
            ..SQUARE
        },
        "trap-b" => FigJamShape {
            type_: ShapeWithTextType::Trapezoid,
            ..SQUARE
        },
        "trap-t" => FigJamShape {
            type_: ShapeWithTextType::Trapezoid,
            flip_y: true,
            ..SQUARE
        },
        "tri" => FigJamShape {
            type_: ShapeWithTextType::TriangleUp,
            ..SQUARE
        },
        "flip-tri" => FigJamShape {
            type_: ShapeWithTextType::TriangleDown,
            ..SQUARE
        },
        "doc" | "lin-doc" | "tag-doc" => DOCUMENT,
        "docs" => FigJamShape {
            type_: ShapeWithTextType::DocumentMultiple,
            ..SQUARE
        },
        "sl-rect" => FigJamShape {
            type_: ShapeWithTextType::ManualInput,
            ..SQUARE
        },
        "win-pane" => FigJamShape {
            type_: ShapeWithTextType::InternalStorage,
            ..SQUARE
        },
        "notch-pent" => FigJamShape {
            type_: ShapeWithTextType::Pentagon,
            ..SQUARE
        },
        "delay" => ROUNDED,
        // Every figure FigJam has nothing like becomes a plain rectangle.
        _ => SQUARE,
    }
}
