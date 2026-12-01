use super::*;

use crate::variable::VariableType;

#[derive(Debug, Clone)]
pub struct InferenceConstraints {
    var_constraints: Constraints,
    seq_constraints: Vec<Constraint>,
}

impl ConstraintResolver for InferenceConstraints {
    fn notify_constraint(&mut self, var_id: VarId, constraint: Constraint) {
        for i in self.iterate() {
            if i == var_id {
                self.set_constraint(i, constraint);
                continue;
            }
            let Constraint::PointsTo(v_, d_) = self.get_constraint(i) else { continue };
            if v_ != var_id { continue; }
            match constraint {
                Constraint::None => {},
                Constraint::PointsTo(v, d) => self.set_constraint(i, Constraint::PointsTo(v, d_+d)),
                Constraint::HasType (t, d) => self.set_constraint(i, Constraint::HasType (t, d_+d)),
            }
        }
    }

    fn get_constraint(&self, var_id: VarId) -> Constraint {
        if Self::is_seq_var(var_id) {
            self.seq_constraints[self.invert_var_id(var_id)]
        } else {
            self.var_constraints.get_constraint(var_id)
        }
    }

    fn merge_types(&mut self, t1: TypeId, t2: TypeId) -> bool {
        let common_types = &mut self.var_constraints.common_types;
        let Some(t) = common_types[t1].intersect(&common_types[t2]) else {
            return false
        };
        if t1 == t2 {
            common_types[t1] = t;
        } else if t1 < t2 {
            common_types[t1] = t;
            common_types.remove(t2);
            self.notify_type_change(t2, t1);
        } else {
            common_types[t2] = t;
            common_types.remove(t1);
            self.notify_type_change(t1, t2);
        }
        true
    }
}

impl InferenceConstraints {
    pub fn from(c: Constraints, max_seq_binding: usize) -> Self {
        Self { var_constraints: c, seq_constraints: vec![Constraint::None; max_seq_binding+1] }
    }

    fn get_constraint_mut(&mut self, var_id: VarId) -> &mut Constraint {
        if Self::is_seq_var(var_id) {
            let var_id = self.invert_var_id(var_id);
            &mut self.seq_constraints[var_id]
        } else {
            &mut self.var_constraints.var_constraints[var_id]
        }
    }

    fn set_constraint(&mut self, var_id: VarId, constraint: Constraint) {
        if Self::is_seq_var(var_id) {
            let id = self.invert_var_id(var_id);
            self.seq_constraints[id] = constraint;
        } else {
            self.var_constraints.var_constraints[var_id] = constraint;
        }
    }

    /// Type old_t_id was removed, because it merged with new_t_id.
    /// Everyone should adjust their type pointer.
    fn notify_type_change(&mut self, old_t_id: TypeId, new_t_id: TypeId) {
        for i in self.iterate() {
            let Constraint::HasType(t, _) = self.get_constraint_mut(i) else { continue };
            if *t == old_t_id { *t = new_t_id; }
            if *t > old_t_id  { *t -= 1; } // we moved the types
        }
    }

    /// Iterate through all var ids in this constraint.
    fn iterate(&self) -> Vec<usize> {
        let i1 = 0..self.var_constraints.var_constraints.len();
        let i2 = (0..self.seq_constraints.len()).map(|i| self.invert_var_id(i));
        i1.chain(i2).collect()
    }

    /// TODO describe
    pub fn intersect_types(&mut self, t1: &VariableType, t2: &VariableType) -> bool {
        let (d1,d2) = (t1.get_depth(), t2.get_depth());
        match (t1.get_binding(), t2.get_binding().map(|i| self.invert_var_id(i))) {
            (None, None) => t1.is_assignable_to(t2),
            (None, Some(v)) => {
                if d1 < d2 { return false }
                let d = d1-d2;
                let t = t1.unwrap_depth(d1).clone();
                let t_id = self.var_constraints.add_common_type(t);
                add_constraint(self, v, Constraint::HasType(t_id, d))
            },
            (Some(v), None) => {
                if d2 < d1 { return false }
                let d = d2-d1;
                let t = t2.unwrap_depth(d2).clone();
                let t_id = self.var_constraints.add_common_type(t);
                add_constraint(self, v, Constraint::HasType(t_id, d))
            },
            (Some(v1), Some(v2)) => {
                if d1 >= d2 {
                    add_constraint(self, v2, Constraint::PointsTo(v1, d1-d2))
                } else {
                    add_constraint(self, v1, Constraint::PointsTo(v2, d2-d1))
                }
            }
        }
    }

    fn is_seq_var(id: VarId) -> bool {
        id > VarId::MAX/2
    }

    fn invert_var_id(&self, id: VarId) -> VarId {
        usize::MAX - id
    }

    pub fn get(mut self, result: Option<VariableType>) -> Interpretation {
        // 1. remove references to seq constraints
        // every used seq constraint should point at var constraint
        let var_count = self.var_constraints.allocated_vars;
        for i in 0..var_count { self.resolve_var(i); }
        // 2. update return type
        let Some(t) = &result else { return Interpretation::new(self.var_constraints, None) };
        let Some(v) = t.get_binding() else { return Interpretation::new(self.var_constraints, result) };
        let result = self.get_type(self.invert_var_id(v)).wrapped_to_depth(t.get_depth());
        if let Some(id) = result.get_binding() {
            assert!(!Self::is_seq_var(id));
        }
        Interpretation::new(self.var_constraints, Some(result))
    }

    fn resolve_var(&mut self, var_id: VarId) {
        let Constraint::PointsTo(v, d) = self.get_constraint(var_id) else { return };
        if !Self::is_seq_var(v) { return }
        if d == 0 {
            self.set_constraint(var_id, Constraint::None);
            self.notify_constraint(v, Constraint::PointsTo(var_id, 0));
        } else {
            // if there is something that is exactly this seq var, it should be handled first
            for i in var_id..self.var_constraints.allocated_vars {
                if Constraint::PointsTo(v, 0) == self.var_constraints.var_constraints[i] {
                    self.set_constraint(i, Constraint::None);
                    self.notify_constraint(v, Constraint::PointsTo(i, 0));
                    return
                }
            }
            // if not, create a fresh variable
            let fresh_id = self.var_constraints.allocated_vars+self.var_constraints.fresh_var_count;
            self.notify_constraint(v, Constraint::PointsTo(fresh_id, 0));
            self.var_constraints.fresh_var_count += 1;
        }
    }

    fn get_type(&self, var_id: VarId) -> VariableType {
        match self.get_constraint(var_id) {
            Constraint::None => VariableType::Any(var_id),
            Constraint::PointsTo(v, d) => VariableType::Any(v).wrapped_to_depth(d),
            Constraint::HasType (t, d) => self.var_constraints.common_types[t].clone().wrapped_to_depth(d),
        }
    }
}
