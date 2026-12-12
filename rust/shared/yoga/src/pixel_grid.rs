//! `yoga/algorithm/PixelGrid.cpp` of the OpenPencil fork (grid branch `d96884e`). Pairdraw sets
//! the point scale factor to 0, which makes every rounding a no-op, but the port keeps both
//! functions so a config with a scale rounds exactly as the fork does.

use crate::enums::Dimension;
use crate::enums::PhysicalEdge;
use crate::node::{NodeId, Tree};
use crate::numeric::{UNDEFINED, inexact_equals_f64};

/// `roundValueToPixelGrid`: returns Yoga's undefined (NaN) when the result or the scale is NaN.
pub fn round_value_to_pixel_grid(
    value: f64,
    point_scale_factor: f64,
    force_ceil: bool,
    force_floor: bool,
) -> f32 {
    let mut scaled_value = value * point_scale_factor;
    // The C++ computes `fractial` so that `floor(scaledValue) = scaledValue - fractial`; for a
    // negative `fmod` result it adds 1.
    let mut fractial = scaled_value % 1.0;
    if fractial < 0.0 {
        fractial += 1.0;
    }
    if inexact_equals_f64(fractial, 0.0) {
        scaled_value -= fractial;
    } else if inexact_equals_f64(fractial, 1.0) || force_ceil {
        scaled_value = scaled_value - fractial + 1.0;
    } else if force_floor {
        scaled_value -= fractial;
    } else {
        scaled_value = scaled_value - fractial
            + if !fractial.is_nan() && (fractial > 0.5 || inexact_equals_f64(fractial, 0.5)) {
                1.0
            } else {
                0.0
            };
    }
    if scaled_value.is_nan() || point_scale_factor.is_nan() {
        UNDEFINED
    } else {
        (scaled_value / point_scale_factor) as f32
    }
}

/// `roundLayoutResultsToPixelGrid`: rounds a subtree's positions and dimensions in place.
pub fn round_layout_results_to_pixel_grid(
    tree: &mut Tree<'_>,
    node: NodeId,
    absolute_left: f64,
    absolute_top: f64,
) {
    let point_scale_factor = tree.config().point_scale_factor() as f64;

    let Some(node_ref) = tree.node(node) else {
        return;
    };
    let node_left = node_ref.layout().position(PhysicalEdge::Left) as f64;
    let node_top = node_ref.layout().position(PhysicalEdge::Top) as f64;
    let node_width = node_ref.layout().dimension(Dimension::Width) as f64;
    let node_height = node_ref.layout().dimension(Dimension::Height) as f64;
    let node_type = node_ref.node_type();
    let child_count = node_ref.children().len();

    let absolute_node_left = absolute_left + node_left;
    let absolute_node_top = absolute_top + node_top;
    let absolute_node_right = absolute_node_left + node_width;
    let absolute_node_bottom = absolute_node_top + node_height;

    if point_scale_factor != 0.0 {
        // A node with a measure function never rounds its size down, as that could truncate text.
        let text_rounding = node_type == crate::node::NodeType::Text;

        let rounded_left =
            round_value_to_pixel_grid(node_left, point_scale_factor, false, text_rounding);
        let rounded_top =
            round_value_to_pixel_grid(node_top, point_scale_factor, false, text_rounding);

        // A dimension close to a whole number after scaling is not fractional.
        let scaled_node_width = node_width * point_scale_factor;
        let has_fractional_width =
            !inexact_equals_f64(scaled_node_width.round(), scaled_node_width);
        let scaled_node_height = node_height * point_scale_factor;
        let has_fractional_height =
            !inexact_equals_f64(scaled_node_height.round(), scaled_node_height);

        let rounded_right = round_value_to_pixel_grid(
            absolute_node_right,
            point_scale_factor,
            text_rounding && has_fractional_width,
            text_rounding && !has_fractional_width,
        );
        let rounded_bottom = round_value_to_pixel_grid(
            absolute_node_bottom,
            point_scale_factor,
            text_rounding && has_fractional_height,
            text_rounding && !has_fractional_height,
        );
        let rounded_absolute_left =
            round_value_to_pixel_grid(absolute_node_left, point_scale_factor, false, text_rounding);
        let rounded_absolute_top =
            round_value_to_pixel_grid(absolute_node_top, point_scale_factor, false, text_rounding);

        if let Some(node_ref) = tree.node_mut(node) {
            node_ref
                .layout_mut()
                .set_position(PhysicalEdge::Left, rounded_left);
            node_ref
                .layout_mut()
                .set_position(PhysicalEdge::Top, rounded_top);
            node_ref
                .layout_mut()
                .set_dimension(Dimension::Width, rounded_right - rounded_absolute_left);
            node_ref
                .layout_mut()
                .set_dimension(Dimension::Height, rounded_bottom - rounded_absolute_top);
        }
    }

    for index in 0..child_count {
        let Some(child) = tree.children(node).and_then(|c| c.get(index)).copied() else {
            break;
        };
        round_layout_results_to_pixel_grid(tree, child, absolute_node_left, absolute_node_top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn whole_values_stay_put() {
        assert_eq!(round_value_to_pixel_grid(10.0, 2.0, false, false), 10.0);
        assert_eq!(round_value_to_pixel_grid(-4.0, 1.0, false, false), -4.0);
    }

    #[test]
    fn halves_round_up_and_force_flags_win() {
        // 1.25 scaled by 2 is 2.5, whose half rounds up to 3, back to 1.5.
        assert_eq!(round_value_to_pixel_grid(1.25, 2.0, false, false), 1.5);
        // 0.75 at scale 1 has fraction 0.75 -> ceil.
        assert_eq!(round_value_to_pixel_grid(0.75, 1.0, false, false), 1.0);
        assert_eq!(round_value_to_pixel_grid(0.75, 1.0, false, true), 0.0);
        assert_eq!(round_value_to_pixel_grid(0.25, 1.0, true, false), 1.0);
    }

    #[test]
    fn negative_fractions_use_floor_plus_one() {
        assert_eq!(round_value_to_pixel_grid(-0.75, 1.0, false, false), -1.0);
        assert_eq!(round_value_to_pixel_grid(-1.25, 1.0, false, false), -1.0);
    }

    #[test]
    fn undefined_stays_undefined() {
        assert!(round_value_to_pixel_grid(f64::NAN, 1.0, false, false).is_nan());
        assert!(round_value_to_pixel_grid(1.0, f64::NAN, false, false).is_nan());
        assert!(round_value_to_pixel_grid(1.4, 0.0, false, false).is_nan());
    }

    #[test]
    fn a_zero_point_scale_leaves_layout_untouched() {
        let mut tree = Tree::new(Config::default());
        let root = tree.new_node();
        if let Some(node) = tree.node_mut(root) {
            node.layout_mut().set_dimension(Dimension::Width, 10.25);
            node.layout_mut().set_dimension(Dimension::Height, 20.75);
            node.layout_mut().set_position(PhysicalEdge::Left, 1.5);
            node.layout_mut().set_position(PhysicalEdge::Top, 2.5);
        }
        tree.config_mut().set_point_scale_factor(0.0);
        round_layout_results_to_pixel_grid(&mut tree, root, 0.0, 0.0);
        let layout = tree.layout(root).expect("the root exists");
        assert_eq!(layout.dimension(Dimension::Width), 10.25);
        assert_eq!(layout.dimension(Dimension::Height), 20.75);
        assert_eq!(layout.position(PhysicalEdge::Left), 1.5);
        assert_eq!(layout.position(PhysicalEdge::Top), 2.5);
    }

    #[test]
    fn a_scale_rounds_positions_and_sizes() {
        let mut tree = Tree::new(Config::default());
        let root = tree.new_node();
        if let Some(node) = tree.node_mut(root) {
            node.layout_mut().set_dimension(Dimension::Width, 10.25);
            node.layout_mut().set_dimension(Dimension::Height, 20.75);
            node.layout_mut().set_position(PhysicalEdge::Left, 1.25);
            node.layout_mut().set_position(PhysicalEdge::Top, 2.25);
        }
        tree.config_mut().set_point_scale_factor(2.0);
        round_layout_results_to_pixel_grid(&mut tree, root, 0.0, 0.0);
        let layout = tree.layout(root).expect("the root exists");
        // Width is rounded from the absolute edges: left 1.25 -> 1.5, right 11.5 -> 11.5.
        assert_eq!(layout.dimension(Dimension::Width), 10.0);
        assert_eq!(layout.dimension(Dimension::Height), 20.5);
        assert_eq!(layout.position(PhysicalEdge::Left), 1.5);
        assert_eq!(layout.position(PhysicalEdge::Top), 2.5);
    }
}
