mod constraints;
mod sequence_constraints;
mod constraint_resolver;
mod inference_constraints;
mod interpretation;
pub mod expectation;

pub type VarId = usize;
pub type TypeId = usize;
pub type Depth = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constraint {
    None,                   // T(x) == T(x) ... x is unconstrained
    PointsTo(VarId, Depth), // T(x) == T(y)^d and y is unconstrained
    HasType(TypeId, Depth), // T(x) == t^d
}

use constraint_resolver::{ConstraintResolver, add_constraint};
pub use constraints::Constraints;
pub use inference_constraints::InferenceConstraints;
pub use interpretation::Interpretation;
pub use sequence_constraints::SequenceConstraints;
