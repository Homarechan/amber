// Error management module

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct SemanticError(pub String);

impl fmt::Display for SemanticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Semantic error: {}", self.0)
    }
}

impl std::error::Error for SemanticError {}
