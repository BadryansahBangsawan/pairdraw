//! Prototype panel and play app logic (`src/app/editor/prototype/`): reaction editing, the
//! destination lists and the play viewport math.

pub mod destinations;
pub mod reactions;
pub mod scroll;
pub mod viewport;

pub use reactions::{
    ActionChoice, DEFAULT_TIMEOUT_DELAY, DEFAULT_TRANSITION_DURATION, action_choice,
    add_conditional_block, create_reaction, remove_conditional_block, set_action_choice,
    set_action_type, set_conditional_condition, set_conditional_target, set_delay, set_navigation,
    set_target, set_transition, set_transition_curve, set_transition_duration,
    set_transition_easing, set_transition_spring, set_trigger_type, set_variable_mode_target,
    set_variable_target, set_variable_value, trigger_has_delay, with_reaction,
    with_reaction_change, without_reaction,
};
