//! The platform's `/CompareCfg` report built on the apply check's tree diff.
//!
//! The crate does not read XML or `.cf`: it takes the objects and element
//! changes `ibcmd_apply_check::diff_trees` found and renders them in the
//! platform's text form (`Brief`/`Full`, UTF-16LE) or as JSON.

pub mod bodies;
pub mod body_text;
pub mod hierarchy;
pub mod labels;
pub mod report;
pub mod text;
pub mod values;

pub use bodies::{BodyFileNode, BodyNode, diff_bodies};
pub use body_text::{BodyTextInfo, Hunk, HunkKind, TextDiff};
pub use hierarchy::expand_inline_children;
pub use labels::{English, Labels, Russian};
pub use report::{
    Inline, ObjectNode, Property, PropertyNode, Report, Status, attach_body_property, build_report,
};
pub use text::{
    ENGLISH_MAIN_VS_FILE_TEXTS, ENGLISH_TEXTS, MAIN_VS_FILE_TEXTS, RUSSIAN_TEXTS, Texts,
    render_text,
};
pub use values::Language;
