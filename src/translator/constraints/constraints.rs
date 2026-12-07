use std::fmt::Display;

use crate::variable::VariableType;

use super::*;

#[derive(Debug, Clone)]
pub struct Constraints {
    pub var_constraints: Vec<Constraint>,
    pub common_types: Vec<VariableType>,
    pub allocated_vars: usize,
    pub fresh_var_count: usize,
}

impl ConstraintResolver for Constraints {
    /// var_id now has a constraint. Everyone update! (if you point to it of course)
    /// We pass the constraint directly, because we want to be able to constraint fresh variables.
    fn notify_constraint(&mut self, var_id: VarId, constraint: Constraint) {
        for i in 0..self.allocated_vars {
            if i == var_id {
                self.var_constraints[i] = constraint;
                continue;
            }
            let Constraint::PointsTo(v_, d_) = &mut self.var_constraints[i] else { continue };
            if *v_ != var_id { continue; }
            match constraint {
                Constraint::None => {},
                Constraint::PointsTo(v, d) => self.var_constraints[i] = Constraint::PointsTo(v, *d_+d),
                Constraint::HasType (t, d) => self.var_constraints[i] = Constraint::HasType (t, *d_+d),
            }
        }
    }

    /// Get constraints of var_id.
    /// Use this function instead of going directly to var_constraints if its possible that var_id
    /// is fresh.
    fn get_constraint(&self, var_id: VarId) -> Constraint {
        assert!(var_id < self.allocated_vars+self.fresh_var_count);
        if var_id >= self.allocated_vars {
            Constraint::None
        } else {
            self.var_constraints[var_id]
        }
    }

    /// These types should be the same (every variable pointing at one should also point at other).
    /// We expect that intersecting types of depth 0 always has depth 0.
    fn merge_types(&mut self, t1: TypeId, t2: TypeId) -> bool {
        let Some(t) = self.common_types[t1].intersect(&self.common_types[t2]) else {
            return false
        };
        if t1 == t2 {
            self.common_types[t1] = t;
        } else if t1 < t2 {
            self.common_types[t1] = t;
            self.common_types.remove(t2);
            self.notify_type_change(t2, t1);
        } else {
            self.common_types[t2] = t;
            self.common_types.remove(t1);
            self.notify_type_change(t1, t2);
        }
        true
    }
}

impl Constraints {
    pub fn new(allocated_vars: usize) -> Self {
        Self { var_constraints: vec![Constraint::None; allocated_vars], common_types: vec![], allocated_vars, fresh_var_count: 0 }
    }

    pub fn get_type(&self, var_id: VarId) -> VariableType {
        match self.get_constraint(var_id) {
            Constraint::None => VariableType::Any(var_id),
            Constraint::PointsTo(v, d) => VariableType::Any(v).wrapped_to_depth(d),
            Constraint::HasType (t, d) => self.common_types[t].clone().wrapped_to_depth(d),
        }
    }

    pub fn get_size(&self) -> usize {
        self.allocated_vars
    }

    /// Type old_t_id was removed, because it merged with new_t_id.
    /// Everyone should adjust their type pointer.
    fn notify_type_change(&mut self, old_t_id: TypeId, new_t_id: TypeId) {
        for i in 0..self.allocated_vars {
            let Constraint::HasType(t, _) = &mut self.var_constraints[i] else { continue };
            if *t == old_t_id { *t = new_t_id; }
            if *t > old_t_id  { *t -= 1; } // we moved the types
        }
    }

    /// Only care about a certain number of variables.
    pub fn cut_to(mut self, var_count: usize) -> Self {
        assert!(var_count <= self.allocated_vars);
        if self.fresh_var_count > 0 {
            let dropped_vars = self.allocated_vars - var_count;
            for i in 0..var_count {
                let Constraint::PointsTo(v, _) = &mut self.var_constraints[i] else { continue };
                if *v >= self.allocated_vars {
                    *v = *v - dropped_vars;
                }
            }
        }
        self.allocated_vars = var_count;
        // SAFETY: we shrink and everything was initialized.
        unsafe { self.var_constraints.set_len(self.allocated_vars) }
        self.update_fresh_vars();
        self
    }

    /// Merge two type constraints.
    /// false if the constraints are in collision.
    ///
    /// Examples (here x,y,z are types of some unresolved variables, and & splits the constraints):
    ///  x == int & x == y
    ///    -> x == y == int
    ///
    ///  x == [y] == [[z]] & z == int
    ///    -> x == [[int]] ...
    pub fn merge(&mut self, other: Self) -> bool {
        assert_eq!(self.allocated_vars, other.allocated_vars);
        // rename fresh bindings, so they dont collide
        if other.fresh_var_count > 0 {
            for f in 0..self.fresh_var_count {
                let to_rename = self.allocated_vars + f;
                let new_fresh_id = to_rename + other.fresh_var_count;
                // rename all occurrences
                for i in 0..self.allocated_vars {
                    let Constraint::PointsTo(v, _) = &mut self.var_constraints[i] else { continue };
                    if *v == to_rename { *v = new_fresh_id }
                }
            }
            self.fresh_var_count += other.fresh_var_count;
        }
        let mut type_mapping: Vec<(TypeId, TypeId)> = vec![];
        for i in 0..self.allocated_vars {
            let mut constraint = other.get_constraint(i).clone();
            if let Constraint::HasType(t_id, _) = &mut constraint {
                if let Some(p) = type_mapping.iter().position(|(t, _)| t == t_id) {
                    // the type has already been registered
                    *t_id = type_mapping[p].1;
                } else {
                    // the type has not been registered yet
                    let t = other.common_types[*t_id].clone();
                    let new_type_id = self.add_common_type(t);
                    type_mapping.push((*t_id, new_type_id));
                    *t_id = new_type_id;
                }
            }

            if !add_constraint(self, i, other.get_constraint(i)) { return false }
        }
        self.update_fresh_vars();
        true
    }

    pub fn intersect_types(&mut self, t1: &VariableType, t2: &VariableType) -> bool {
        let (d1,d2) = (t1.get_depth(), t2.get_depth());
        match (t1.get_binding(), t2.get_binding()) {
            (None, None) => t1.is_assignable_to(t2),
            (None, Some(v)) => {
                if d1 < d2 { return false }
                let d = d1-d2;
                let t = t1.unwrap_depth(d1).clone();
                let t_id = self.add_common_type(t);
                add_constraint(self, v, Constraint::HasType(t_id, d))
            },
            (Some(v), None) => {
                if d2 < d1 { return false }
                let d = d2-d1;
                let t = t2.unwrap_depth(d2).clone();
                let t_id = self.add_common_type(t);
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

    /// Remove unused fresh variables
    pub fn update_fresh_vars(&mut self) {
        let mut removed_fresh_vars = 0;
        for f in 0..self.fresh_var_count {
            // we only keep it if something points to it
            let mut is_used = false;
            for i in 0..self.allocated_vars {
                let Constraint::PointsTo(v, _) = &mut self.var_constraints[i] else { continue };
                if *v == f { 
                    *v -= removed_fresh_vars;
                    is_used = true;
                }
            }
            if !is_used { removed_fresh_vars += 1 }
        }
    }

    fn get_eq_classes(&self) -> Vec<EqClass> {
        let mut is_in_eq_class = vec![false; self.allocated_vars];
        let mut eq_classes: Vec<EqClass> = vec![]; // id, true - type / false - var, depth
        for i in 0..self.allocated_vars {
            if is_in_eq_class[i] { continue; }
            let mut eq_class = EqClass::new();
            match self.var_constraints[i] {
                Constraint::None => {
                    eq_class.push((i, false, 0));
                    is_in_eq_class[i] = true;
                    for j in i+1..self.allocated_vars {
                        // they can only point at this one
                        let Constraint::PointsTo(v, d) = self.var_constraints[j] else { continue };
                        if v == i { 
                            eq_class.push((j, false, d)) ;
                            is_in_eq_class[j] = true;
                        }
                    }
                },
                Constraint::PointsTo(v, d) => {
                    eq_class.push((i, false, d));
                    eq_class.push((v, false, 0));
                    is_in_eq_class[i] = true;
                    is_in_eq_class[v] = true;
                    for j in i+1..self.allocated_vars {
                        let Constraint::PointsTo(v_, d) = self.var_constraints[j] else { continue };
                        if v_ == v { 
                            eq_class.push((j, false, d));
                            is_in_eq_class[j] = true;
                        }
                    }
                },
                Constraint::HasType(t, d) => {
                    eq_class.push((i, false, d));
                    eq_class.push((t, true,  0));
                    is_in_eq_class[i] = true;
                    for j in i+1..self.allocated_vars {
                        let Constraint::HasType(t_, d) = self.var_constraints[j] else { continue };
                        if t_ == t { 
                            eq_class.push((j, false, d));
                            is_in_eq_class[j] = true;
                        }
                    }
                }
            }
            if eq_class.len() > 1 {
                eq_classes.push(eq_class);
            }
        }
        eq_classes
    }

    fn print_eq_class(&self, c: EqClass, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some(max_depth) = c.iter().map(|(_,_,d)| *d).max() else { return Ok(()) };
        for (i,e) in c.iter().enumerate() {
            if i != 0 { write!(f, " == ")? }
            let d = max_depth-e.2;
            if e.1 {
                // type
                let t = &self.common_types[e.0];
                for _ in 0..d { write!(f, "[")? }
                write!(f, "{t}")?;
                for _ in 0..d { write!(f, "]")? }
            } else {
                // var
                for _ in 0..d { write!(f, "[")? }
                write!(f, "{}", e.0)?;
                for _ in 0..d { write!(f, "]")? }
            }
        }
        Ok(())
    }

    /// Add a type to the pool of common types and return its id.
    /// This type is expected to be unambiguous with depth 0.
    pub fn add_common_type(&mut self, t: VariableType) -> TypeId {
        self.common_types.push(t);
        self.common_types.len()-1
    }

    /// Checks that this does not create any constraints.
    pub fn is_empty(&self) -> bool {
        self.var_constraints.iter().all(|c| *c == Constraint::None)
    }

    pub fn get_types(&self, var_count: usize) -> Vec<VariableType> {
        let mut out = Vec::with_capacity(var_count);
        for i in 0..var_count {
            out.push(self.get_type(i));
        }
        out
    }
}

type EqClass = Vec<(usize, bool, Depth)>; // id, true - type / false - var, depth

impl Display for Constraints {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let eq_classes = self.get_eq_classes();
        for (i, c) in eq_classes.into_iter().enumerate() {
            if i != 0 { write!(f, " && ")? }
            write!(f, "(")?;
            self.print_eq_class(c, f)?;
            write!(f, ")")?;
        }
        Ok(())
    }
}
