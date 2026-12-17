use super::*;

pub use crate::framework::model::*;

pub struct DexActivityRuntime {
    pub(in crate::dex_run) program: std::rc::Rc<DexProgram>,
    pub(in crate::dex_run) class_descriptor: String,
    pub(in crate::dex_run) method_signature: String,
    pub(in crate::dex_run) result: String,
    pub(in crate::dex_run) last_view_snapshot: std::cell::RefCell<Option<DexViewSnapshot>>,
}
