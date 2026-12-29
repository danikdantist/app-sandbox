//! Lets this backend call another one on behalf of the caller of the current request.
//!
//! The adapter that accepted the request seals the credential, the adapter that sends the next one opens it. The code
//! between them passes a [`Caller`] on and can neither read nor print what is inside.

use std::fmt;
use std::sync::Arc;

/// Connects the adapter that seals with the adapter that opens. The composition root gives clones of one link to both
/// and to nobody else.
#[derive(Clone)]
pub struct Link(Arc<()>);

impl Link {
    /// A link of its own: it opens only what it or its clones sealed.
    #[allow(clippy::new_without_default)] // a default link would look like a shared one
    pub fn new() -> Self {
        Self(Arc::new(()))
    }

    /// Wraps the credential of a caller.
    pub fn seal(&self, credential: &str) -> Caller {
        Caller { credential: credential.to_owned(), sealed_by: Arc::clone(&self.0) }
    }

    /// Returns the credential of a caller that this link sealed.
    pub fn open<'a>(&self, caller: &'a Caller) -> Option<&'a str> {
        Arc::ptr_eq(&self.0, &caller.sealed_by).then_some(caller.credential.as_str())
    }
}

/// Stands for the caller of the current request.
pub struct Caller {
    credential: String,
    sealed_by: Arc<()>,
}

impl fmt::Debug for Caller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Caller(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_link_that_sealed_a_caller_opens_it() {
        let link = Link::new();
        let caller = link.seal("secret");
        assert_eq!(link.clone().open(&caller), Some("secret"));
        assert_eq!(Link::new().open(&caller), None);
    }

    #[test]
    fn a_caller_does_not_print_its_credential() {
        assert_eq!(format!("{:?}", Link::new().seal("secret")), "Caller(..)");
    }
}
