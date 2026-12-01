use super::*;
use crate::variable::VariableType;

/// Expectations are used only for testing of Constraints.
/// I made them because I thought they are an elegant way of representing the meaning of Constraints.

#[derive(Debug)]
pub struct ConstraintExpectation {
    result:  Option<VariableType>,
    equals:  Vec<Vec<VariableType>>,
    differs: Vec<(VariableType, VariableType)>,
    without_constraints: bool,
}

impl ConstraintExpectation {
    pub fn new(result: Option<VariableType>) -> Self {
        Self { result, equals: vec![], differs: vec![], without_constraints: false }
    }

    pub fn where_equals(self, equals: Vec<Vec<VariableType>>) -> Self {
        assert!(!self.without_constraints);
        Self { equals, ..self }
    }

    pub fn without_constraints(self) -> Self {
        assert!(self.equals .is_empty());
        assert!(self.differs.is_empty());
        Self { without_constraints: true, ..self }
    }

    pub fn matches(&self, i: &Interpretation) -> bool {
        if !self.result_matches(i)  { return false }
        if self.without_constraints {
            return self.is_without_constraints(i)
        }
        if !self.equals_matches(i)  { return false }
        if !self.differs_matches(i) { return false }
        true
    }

    fn result_matches(&self, i: &Interpretation) -> bool {
        // check return type
        let Some(expected_result) = &self.result else {
            return i.result.is_none()
        };
        let Some(actual_result) = &i.result else {
            return false
        };
        let Some(actual_v) = actual_result.get_binding() else {
            return expected_result == actual_result
        };
        let Some(expected_v) = expected_result.get_binding() else {
            return false
        };
        let mut expected_depth = expected_result.get_depth();
        if expected_v != actual_v {
            // maybe expected_v points to actual_v
            let Constraint::PointsTo(v_, d_) = i.constraints.get_constraint(expected_v) else { return false };
            if v_ != actual_v { return false }
            expected_depth += d_;
        }
        if actual_result.get_depth() != expected_depth {
            false
        } else {
            true
        }
    }

    fn is_without_constraints(&self, i: &Interpretation) -> bool {
        for v in 0..i.constraints.get_size() {
            let Constraint::None = i.constraints.get_constraint(v) else { return false };
        }
        true
    }

    fn equals_matches(&self, i: &Interpretation) -> bool {
        for eq in &self.equals {
            for t1 in 1..eq.len() {
                let t2 = t1-1;
                let t1 = self.get_type(&eq[t1], i);
                let t2 = self.get_type(&eq[t2], i);
                if !t1.strictly_matches(&t2) { return false }
            }
        }
        true
    }

    fn differs_matches(&self, i: &Interpretation) -> bool {
        for df in &self.differs {
            let t1 = self.get_type(&df.0, i);
            let t2 = self.get_type(&df.1, i);
            if t1.strictly_matches(&t2) { return false }
        }
        true
    }

    fn get_type(&self, t: &VariableType, i: &Interpretation) -> VariableType {
        if let Some(v) = t.get_binding() {
            i.constraints.get_type(v).wrapped_to_depth(t.get_depth())
        } else {
            t.clone()
        }
    }
}

pub fn validate(ints: Vec<Interpretation>, exps: Vec<ConstraintExpectation>) {
    assert_eq!(ints.len(), exps.len());
    let mut matched = vec![vec![false; ints.len()]; exps.len()];
    for (ei,e) in exps.iter().enumerate() {
        for (ii,i) in ints.iter().enumerate() {
            matched[ei][ii] = e.matches(i);
        }
    }
    'int_loop: for i in 0..ints.len() {
        for e in 0..exps.len() {
            if matched[e][i] { continue 'int_loop }
        }
        assert!(false, "interpretation {} matched no expectation", ints[i]);
    }
    // check that each expectation is mappable to distinct interpretation
    // we can remove anything that matched every interpretation
    let matched: Vec<&Vec<bool>> = matched.iter().filter(|e| e.contains(&false)).collect();
    assert!(validate_rec(0, &matched, &mut vec![false; ints.len()]))
}

fn validate_rec(cur: usize, matched: &Vec<&Vec<bool>>, connected: &mut Vec<bool>) -> bool {
    if cur == matched.len() { return true }
    for (ii,i) in matched[cur].iter().enumerate() {
        if !i { continue }
        if connected[ii] { continue }
        connected[ii] = true;
        if validate_rec(cur+1, matched, connected) { return true }
        connected[ii] = false; // not feasible with this connection
    }
    return false
}

#[macro_export]
macro_rules! exp {
    // ---------- internal: one term ----------
    // A bare identifier -> Int, Pos, ...
    (@term $t:ident) => {
        $crate::vtype!($t)
    };
    // A bare literal -> 0, 1, ...
    (@term $n:literal) => {
        $crate::vtype!(Any($n))
    };
    // A bracket group -> start counting depth at 1
    (@term [ $($inner:tt)+ ]) => {
        $crate::exp!(@depth (1) $($inner)+)
    };

    // ---------- internal: inside brackets ----------
    (@depth ($d:expr) [ $($inner:tt)+ ]) => {
        $crate::exp!(@depth ($d + 1) $($inner)+)
    };
    (@depth ($d:expr) $t:ident) => {
        $crate::vtype!($t).wrapped_to_depth($d)
    };
    (@depth ($d:expr) $n:literal) => {
        $crate::vtype!(Any($n)).wrapped_to_depth($d)
    };

    // ---------- internal: one eq class ----------
    (@clause $($t:tt)==*) => {
        vec![ $( $crate::exp!(@term $t) ),* ]
    };

    // ---------- without constraints ----------
    ( X => $ret:tt ) => {{
        let ret: $crate::variable::VariableType = $crate::exp!(@term $ret);
        $crate::translator::constraints::expectation::ConstraintExpectation::new(Some(ret)).without_constraints()
    }};

    // ---------- without constraints ----------
    ( X ) => {{
        $crate::translator::constraints::expectation::ConstraintExpectation::new(None).without_constraints()
    }};

    // ---------- with return ----------
    ( $( ( $($t:tt)==* ) )&&* => $ret:tt ) => {{
        let ret: $crate::variable::VariableType = $crate::exp!(@term $ret);
        let equals: Vec<Vec<$crate::variable::VariableType>> = vec![ $( $crate::exp!(@clause $($t)==*) ),* ];
        $crate::translator::constraints::expectation::ConstraintExpectation::new(Some(ret)).where_equals(equals)
    }};

    // ---------- without return ----------
    ( $( ( $($t:tt)==* ) )&&* ) => {{
        let equals: Vec<Vec<$crate::variable::VariableType>> = vec![ $( $crate::exp!(@clause $($t)==*) ),* ];
        $crate::translator::constraints::expectation::ConstraintExpectation::new(None).where_equals(equals)
    }};
}
