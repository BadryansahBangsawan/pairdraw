//! The toasts the token actions show, as a seam: the UI slice implements this over its toast
//! layer, the parity driver records every call.

pub trait Notices {
    fn info(&mut self, message: &str);
    fn warning(&mut self, message: &str);
    fn error(&mut self, message: &str);
}

/// Ignores every notice (for callers that show none).
pub struct NoNotices;

impl Notices for NoNotices {
    fn info(&mut self, _message: &str) {}
    fn warning(&mut self, _message: &str) {}
    fn error(&mut self, _message: &str) {}
}
