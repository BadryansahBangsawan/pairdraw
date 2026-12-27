//! `nodeChangeToProps` (`packages/fig/src/node-change/convert.ts`) and the `.fig` import helpers it
//! calls, over structured values (marker JSON), as the other shared fig crates work.

pub mod annotations;
pub mod blobs;
pub mod convert;
pub mod derived_text;
pub mod effects;
pub mod guides;
pub mod js;
pub mod meta;
pub mod path_text;
pub mod plugin_data;
pub mod plugin_data_io;
pub mod plugin_data_keep;
pub mod prototype;
pub mod rec;
pub mod scales;
pub mod text;
pub mod variable;
mod workers;
