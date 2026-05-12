use crate::token::Span;
use std::fmt;

/// Compilation error
#[derive(Debug, Clone)]
pub enum CompileError {
    LexError {
        span: Span,
        message: String,
    },
    ParseError {
        span: Span,
        message: String,
    },
    SemanticError {
        span: Span,
        message: String,
    },
    RuntimeError {
        message: String,
    },
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::LexError { span, message } => {
                write!(f, "Lexical error at {}: {}", span, message)
            }
            CompileError::ParseError { span, message } => {
                write!(f, "Parse error at {}: {}", span, message)
            }
            CompileError::SemanticError { span, message } => {
                write!(f, "Semantic error at {}: {}", span, message)
            }
            CompileError::RuntimeError { message } => {
                write!(f, "Runtime error: {}", message)
            }
        }
    }
}

impl std::error::Error for CompileError {}

pub type Result<T> = std::result::Result<T, CompileError>;
