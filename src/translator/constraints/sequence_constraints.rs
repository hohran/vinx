use crate::variable::VariableType;
use std::fmt::Display;

#[derive(Debug, Clone)]
pub struct SequenceConstraints {
    types: Vec<VariableType>,
    allocated_vars: usize,
}

impl SequenceConstraints {
    pub fn new(allocated_vars: usize) -> Self {
        let mut types = Vec::with_capacity(allocated_vars);
        for i in 0..allocated_vars { types.push(VariableType::Any(i)) }
        Self { types, allocated_vars }
    }

    /// Get type at certain index.
    pub fn at(&self, at: usize) -> &VariableType {
        assert!(at < self.allocated_vars);
        &self.types[at]
    }

    pub fn get(&self) -> &Vec<VariableType> {
        &self.types
    }

    pub fn intersect_types(&mut self, wt: &VariableType, tt: &VariableType) -> bool {
        if !wt.is_assignable_to(&tt) { return false }
        let Some(v) = tt.get_binding() else {
            return wt.is_assignable_to(&tt);
        };
        // we get the type that tt points to
        let tt = self.at(v).clone().wrapped_to_depth(tt.get_depth());
        if !wt.is_assignable_to(&tt) { return false }
        self.types[v] = wt.unwrap_depth(tt.get_depth()).clone();
        true
    }

    pub fn get_type(&self, t: &VariableType) -> VariableType {
        let Some(v) = t.get_binding() else { return t.clone() };
        self.at(v).clone().wrapped_to_depth(t.get_depth())
    }

    /// Checks that this does not create any constraints.
    pub fn is_empty(&self) -> bool {
        self.types.iter()
            .enumerate()
            .all(|(id, t)| t.strictly_matches(&VariableType::Any(id)))
    }
}

impl Display for SequenceConstraints {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[")?;
        for (i,t) in self.types.iter().enumerate() {
            if i != 0 { write!(f, ", ")? }
            write!(f, "{i} => {t}")?;
        }
        write!(f, "]")
    }
}
