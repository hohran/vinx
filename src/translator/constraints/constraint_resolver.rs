use super::*;

pub trait ConstraintResolver {
    /// var_id now has a constraint. Everyone update! (if you point to it of course)
    /// We pass the constraint directly, because we want to be able to constraint fresh variables.
    fn notify_constraint(&mut self, var_id: VarId, constraint: Constraint);
    fn get_constraint(&self, var_id: VarId) -> Constraint;
    fn merge_types(&mut self, t1: TypeId, t2: TypeId) -> bool;
}

/// Add constraint to a variable.
/// Returns false if it is not applicable.
/// We expect that the constraint is not a pointer to var_id itself.
pub fn add_constraint(cr: &mut impl ConstraintResolver, var_id: VarId, constraint: Constraint) -> bool {
    // println!(" - adding to {var_id}: {constraint:?}");
    match cr.get_constraint(var_id) {
        Constraint::None => {
            if let Constraint::PointsTo(v1, d1) = constraint {
                // make sure we wont point to ourselves
                if let Constraint::PointsTo(v2, d2) = cr.get_constraint(v1) {
                    if v2 == var_id { return d1+d2 == 0 }
                }
            }
            cr.notify_constraint(var_id, constraint);
        }
        Constraint::PointsTo(v1, d1) => {
            match constraint {
                Constraint::None => {},
                Constraint::PointsTo(v2, d2) => {
                    // we might enforce var to point to the same variable
                    if v1 == v2 { return d1 == d2 }
                    // or to point to itself
                    if v2 == var_id { return d2 == 0 }

                    // v2 might be constrained
                    // we use get_constraint function in case v2 is fresh so we dont overflow.
                    match cr.get_constraint(v2) {
                        Constraint::None => {
                            if d1 < d2 {
                                cr.notify_constraint(v1, Constraint::PointsTo(v2, d2-d1));
                            } else {
                                cr.notify_constraint(v2, Constraint::PointsTo(v1, d1-d2));
                            }
                        },
                        Constraint::PointsTo(v3, d3) => {
                            // v2 points to the same variable as var_id
                            if v1 == v3 { return d1 == d2+d3 }
                            if v3 == var_id { return d2+d3 == 0 }
                            let d = d3+d2;
                            if d1 > d {
                                cr.notify_constraint(v3, Constraint::PointsTo(v1, d1-d));
                            } else {
                                cr.notify_constraint(v1, Constraint::PointsTo(v3, d-d1));
                            }
                        },
                        Constraint::HasType(t, d3) => {
                            let d = d3+d2;
                            if d1 > d { return false } // v1 would be t with negative depth
                            cr.notify_constraint(v1, Constraint::HasType(t, d-d1));
                        },
                    };
                }
                Constraint::HasType(t, d2) => {
                    if d1 > d2 { return false } // we should have greater depth than what this type says
                                                // constraint the var we point at and var_id will be redirected
                                                // automatically. you can notice, that var_id will truly have the depth of this
                                                // type equal to just d2
                    cr.notify_constraint(v1, Constraint::HasType(t, d2-d1));
                }
            }
        }
        Constraint::HasType(t1, d1) => {
            match constraint {
                Constraint::None => {},
                Constraint::PointsTo(v, d2) => {
                    match cr.get_constraint(v) {
                        Constraint::None => {
                            if d2 > d1 { return false }
                            cr.notify_constraint(v, Constraint::HasType(t1, d1-d2));
                        },
                        Constraint::PointsTo(v3, d3) => {
                            let d = d2+d3;
                            if d > d1 { return false }
                            cr.notify_constraint(v3, Constraint::HasType(t1, d1-d));
                        },
                        Constraint::HasType(t, d3) => {
                            if d1 != d2+d3 { return false }
                            if !cr.merge_types(t1, t) { return false }
                        },
                    };
                }
                Constraint::HasType(t2, d2) => {
                    // TODO: we expect that the types are atomic and they can intersect only
                    // when their depths are equal
                    if d1 != d2 { return false }
                    if !cr.merge_types(t1, t2) { return false }
                }
            }
        }
    }
    true
}
