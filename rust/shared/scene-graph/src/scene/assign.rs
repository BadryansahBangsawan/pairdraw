//! Silent field writes for readers that build layers in place (the `.pen` reader writes fields
//! with `Object.assign(node, ...)` and no events). Filled by the pen-graph lane.
