use std::fmt;

#[derive(Debug, Clone)]
pub struct Error {
    pub file: String,
    pub line: usize,
    pub message: String,
    pub hint: Option<String>,
}

impl Error {
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Error { file: String::new(), line, message: message.into(), hint: None }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn in_file(mut self, file: &str) -> Self {
        if self.file.is_empty() {
            self.file = file.to_string();
        }
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Error in {} on line {}: {}", self.file, self.line, self.message)?;
        if let Some(h) = &self.hint {
            write!(f, "\n  Hint: {h}")?;
        }
        Ok(())
    }
}
