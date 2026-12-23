//! Naming of ws-common topics owned by the sandbox app.
//!
//! The namespace must match `ws-common` and the frontend.

/// Segment that follows the class in every sandbox topic: `"private:sandbox:…"`.
pub const NAMESPACE: &str = "sandbox";

/// Returns the topic prefix for a class and the sandbox namespace, e.g. `"private:sandbox:"`.
pub fn prefix(class: &str) -> String {
    format!("{class}:{NAMESPACE}:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_class_prefix() {
        assert_eq!(prefix("private"), "private:sandbox:");
        assert_eq!(prefix("presence"), "presence:sandbox:");
    }
}
