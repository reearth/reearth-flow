//! Tests of the quality requirements written as rules, one file per kind of
//! rule, and the helpers shared with the tests of the processor.

mod allowed_children;
mod count;
mod no_mutual_reference;
mod referenced_by;
mod required_children;
pub(super) mod utils;
