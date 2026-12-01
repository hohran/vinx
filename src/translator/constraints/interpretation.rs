use std::fmt::Display;

use crate::variable::VariableType;

use super::*;

#[derive(Debug, Clone)]
pub struct Interpretation {
    pub constraints: Constraints,
    pub result: Option<VariableType>,
}

impl Interpretation {
    pub fn new(constraints: Constraints, result: Option<VariableType>) -> Self {
        Self { constraints, result }
    }
}

impl Display for Interpretation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let is_empty = self.constraints.is_empty();
        if !is_empty {
            write!(f, "{}", self.constraints)?;
        }
        if let Some(t) = &self.result {
            if !is_empty {
                write!(f, " ")?;
            }
            write!(f, "=> {t}")?;
        }
        Ok(())
    }
}
