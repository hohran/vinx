use std::fmt::Display;

use crate::variable::VariableType;

/// Structure for manipulating constraints on types of certain variables.
/// It can be used for type inference or keeping a track of binding mapping.
#[derive(Debug,PartialEq, Eq, Clone, Hash)]
pub struct TypeConstraints {
    types: Vec<VariableType>,
    allocated_vars: usize,
    fresh_var_count: usize,
}

impl TypeConstraints {
    pub fn new(allocated_vars: usize) -> Self {
        Self { types: vec![], allocated_vars, fresh_var_count: 0 }
    }

    pub fn from(types: Vec<VariableType>) -> Self {
        let allocated_vars = types.len();
        Self { types, allocated_vars, fresh_var_count: 0 }
    }

    /// Retrieve constraints containing only specified amount of types.
    pub fn cut_to(mut self, to: usize) -> Self {
        self.resize_to(to);
        Self::from(self.types[..to].to_vec())
    }

    /// Get type at certain index.
    pub fn at(&self, at: usize) -> VariableType {
        if at < self.types.len() {
            self.types[at].clone()
        } else {
            VariableType::Any(at)
        }
    }

    pub fn get_types(&self) -> &Vec<VariableType> {
        &self.types
    }

    /// Maps inverted bindings to fresh ones. This has to be done after oneway_intersect, because
    /// after that we know that inverted bindings pose no restrictions.
    /// The input constraint would usually contain
    /// `[Any(-0)]`, which means that it is an array of something (not bound to any other var).
    /// We then create a new binding, outside of the range of allocated_vars.
    pub fn remove_inverted(&mut self) {
        for i in 0..self.types.len() {
            if i >= self.allocated_vars { return }
            let Some(binding) = self.types[i].get_binding() else { continue };
            if !VariableType::is_binding_inverted(binding) { continue }
            let fresh_type = VariableType::Any(self.allocated_vars + self.fresh_var_count);
            self.set_binding_type(binding, fresh_type);
            self.fresh_var_count += 1;
        }
    }

    /// Allocate space for new_size types.
    /// Does nothing if there is already enough space.
    /// _To reduce the number of types stored, use the method `cut_to`_
    pub fn resize_to(&mut self, new_size: usize) {
        assert!(new_size <= self.allocated_vars+1);
        let current_size = self.types.len();
        if new_size == current_size {
            return;
        }
        for i in current_size..new_size {
            self.types.push(VariableType::Any(i));
        }
    }

    /// Set binding numbers of all ambiguous types, so that they are ascending and starting at 0.
    /// [ Any(12), \[Any(89)], Int, Any(89) ] -> [ Any(0), \[Any(1)], Int, Any(1) ]
    /// FIXME: this should only be used for sequences, not constraints in general
    pub fn refresh_bindings(&mut self) {
        let mut found_bindings = vec![];
        for vt in &mut self.types {
            if let Some(binding) = vt.get_binding() {
                if let Some(n) = found_bindings.iter().position(|b| *b == binding) {
                    vt.set_binding(n);
                } else {
                    vt.set_binding(found_bindings.len());
                    found_bindings.push(binding);
                }
            }
        }
    }

    /// Refine all types of given binding with new_type.
    pub fn set_binding_type(&mut self, binding: usize, new_type: VariableType) {
        self.resize_to(self.allocated_vars);
        for i in 0..self.allocated_vars {
            let vt = &mut self.types[i];
            vt.set_binding_type(binding, &new_type);
        }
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
    pub fn merge(&mut self, mut other: Self) -> bool {
        assert_eq!(self.allocated_vars, other.allocated_vars);
        self.resize_to(self.allocated_vars);
        other.resize_to(self.allocated_vars);
        // rename fresh bindings, so they dont collide
        if other.fresh_var_count > 0 {
            for f in 0..self.fresh_var_count {
                let fresh_var_id = self.allocated_vars + f;
                let new_id = fresh_var_id + other.fresh_var_count;
                self.set_binding_type(fresh_var_id, VariableType::Any(new_id));
            }
        }
        for i in 0..self.allocated_vars {
            let Some(prod) = self.types[i].intersect(&other.types[i]) else { return false };
            if !prod.strictly_matches(&self .types[i]) {
                let new_type = prod.unwrap_depth(self.types[i].get_depth());
                if let Some(b) = self.types[i].get_binding() {
                    self .set_binding_type(b, new_type.clone());
                    other.set_binding_type(b, new_type.clone());
                } else {
                    self.types[i] = new_type.clone();
                }
            }
            if !prod.strictly_matches(&other.types[i]) {
                let new_type = prod.unwrap_depth(other.types[i].get_depth());
                if let Some(b) = other.types[i].get_binding() {
                    other.set_binding_type(b, new_type.clone());
                    self .set_binding_type(b, new_type.clone());
                } else {
                    other.types[i] = new_type.clone();
                }
            }
        }
        true
    }

    // other represents transition constraints: each constraint is either empty, concrete, or its
    // binding is inverted.
    pub fn oneway_intersect(&mut self, other: &mut Self) -> bool {
        // if self.is_empty() { return true; }
        let mut resolved: Vec<Option<bool>> = vec![None; self.types.len()];
        for i in 0..self.types.len() {
            if !self.resolve_var(other, &mut resolved, i) {
                return false;
            }
        }
        true
    }

    fn resolve_var(&mut self, other: &mut Self, resolved: &mut Vec<Option<bool>>, var_id: usize) -> bool {
        // case 0: already resolved
        if resolved[var_id] == Some(true) { return true };
        // mark this var as being currently resolved
        resolved[var_id] = Some(false);
        let t = &self.types[var_id];
        let Some(mut binding) = t.get_binding() else { 
            // case 1a: concrete type (resolved by default)
            resolved[var_id] = Some(true);
            return true;
        };
        let mut depth = t.get_depth();
        if binding == var_id {
            // case 1b: var binds itself - this is ok only if it is not in Vec
            resolved[var_id] = Some(true);
            return depth == 0;
        }
        // if it binds inverted variable we look at that one
        if VariableType::is_binding_inverted(binding) {
            let out = other.walk_bindings(t.with_inverted_binding());
            if let Some(new_binding) = out.get_binding() && VariableType::is_binding_inverted(new_binding) {
                binding = VariableType::invert_binding(new_binding);
                depth = out.get_depth();
            } else {
                    println!("here");
                // constant or inverted binding
                if let Some(out_id) = out.get_binding() && out.get_depth() == 0 {
                    // pointing at unconstrained variable means that this var is also unconstrained
                    assert!(self.resolve_var_with_type(var_id, &VariableType::Any(var_id), resolved));
                    // we also update that variable to point backwards
                    assert!(other.add_constraint(out_id, &VariableType::Any(var_id).with_inverted_binding()));
                } else {
                    println!("self: {}, out: {out}", self.at(var_id));
                    assert!(self.resolve_var_with_type(var_id, &out.with_inverted_binding(), resolved));
                }
                resolved[var_id] = Some(true);
                return true;
            }
        }
        if var_id == binding {
            if depth != 0 { return false }
            let success = self.resolve_var_with_type(var_id, &VariableType::Any(var_id), resolved);
            return success
        }
        if resolved[binding] == Some(false) {
            // if the sibling is currently being processed, we just update and let it handle the resolution
            let new_type = self.types[binding].clone().wrapped_to_depth(depth);
            return self.resolve_var_with_type(var_id, &new_type, resolved)
        }
        if !self.resolve_var(other, resolved, binding) { return false }
        if resolved[var_id] == Some(true) { return true; } // it might have resolved us
        // intersect -> update the type + check nesting recursion
        let new_type = self.types[binding].clone().wrapped_to_depth(depth);
        self.resolve_var_with_type(var_id, &new_type, resolved)
    }

    /// We found the type we want our variable to be. We update it to this type and everything that
    /// points to this variable gets also updated and marked as resolved.
    fn resolve_var_with_type(&mut self, id: usize, var_type: &VariableType, resolved: &mut Vec<Option<bool>>) -> bool {
        let t = &self.types[id];
        let Some(prod) = t.intersect(var_type) else { return false; };
        println!(" ... {t} + {var_type} = {prod}");
        if let Some(binding) = t.get_binding() {
            let binding_type = prod.unwrap_depth(t.get_depth());
            println!(" .. binding_type: {binding_type}");
            for (i, t) in self.types.iter_mut().enumerate() {
                if t.set_binding_type(binding, &binding_type) {
                    resolved[i] = Some(true);
                }
            }
            // TODO: shouldnt we also update the inverse constraint?
        } else {
            self.types[id] = prod;
            resolved[id] = Some(true);
        }
        true
    }

    /// Walks through the bindings of type constraints, until it finds either unambiguous type, or
    /// one with inverted binding. Resolves what the start_type actually looks at.
    /// For example (with start_type only pointing at the first one):
    /// (int)        => int
    /// (1 1)        => 1       // in this case, it returns a pointer to self
    /// (1 [2] int)  => [int]
    /// (-0)         => -0
    /// ([1] [2] -0) => [[-0]]
    fn walk_bindings(&self, start_type: VariableType) -> VariableType {
        let Some(binding) = start_type.get_binding() else {
            return start_type
        };
        if VariableType::is_binding_inverted(binding) {
            return start_type
        }
        let depth = start_type.get_depth();
        let t = self.at(binding);
        if let Some(next_binding) = t.get_binding() {
            if next_binding == binding {
                return start_type
            }
            return self.walk_bindings(VariableType::Any(next_binding).wrapped_to_depth(depth + t.get_depth()))
        } else {
            return t.wrapped_to_depth(depth)
        }
    }

    /// Intersects variable of var_id with a new type.
    /// Returns if it is intersectable with var_type
    pub fn add_constraint(&mut self, id: usize, var_type: &VariableType) -> bool {
        self.resize_to(id+1);
        let var = &self.types[id];
        let Some(prod) = var.intersect(var_type) else { return false; };
        if prod.strictly_matches(var) { return true; }
        if let Some(b) = var.get_binding() {
            self.set_binding_type(b, prod);
        } else {
            self.types[id] = prod;
        }
        true
    }

    /// Intersects var with t. if it changes anything for the var, everything that pointed to it
    /// (including from the inverted constraints) will be updated to the new product.
    /// t has to have unwrap_depth and inverted binding
    /// t has to have greater depth than constr.at(id)
    pub fn add_constraint_and_propagate(&mut self, inv_constr: &mut TypeConstraints, id: usize, t: VariableType) -> bool {
        self.resize_to(id+1);
        let current_constraint = self.at(id);
        let Some(new_type) = current_constraint.intersect(&t) else {
            return false;
        };
        if new_type.strictly_matches(&current_constraint) { return true; } // nothing changed
        let Some(bindings_binding) = current_constraint.get_binding() else {
            // if the constraint var was already set to a concrete type, we just update it
            // this cannot happen now. When we have subtype system, we have to rethink how to
            // propagate the information about the new type being more strict.
            // TODO: a possible idea how to do it is to only propagate a new type of binding if it
            // is not concrete and update all the relevant ones at the end, but that also brings up
            // problems of its own. sorry for the yap.
            self.types[id] = new_type;
            return true;
        };
        // if we intersected [Any(0)] with [Int], we should now constraint Any(0) to Int.
        // thus, we remove some depth to match it.
        let new_constraint = new_type.unwrap_depth(current_constraint.get_depth());
        self.set_binding_type(bindings_binding, new_constraint.clone());
        // the inverted constraints refer to this variable with inverted binding. also if the new
        // constraint points at some variable from the self, the inverted constraints should
        // also point there (thats why we invert the binding for the new constraint type).
        inv_constr.set_binding_type(VariableType::invert_binding(bindings_binding), new_constraint.with_inverted_binding()); // TODO: create a test which fails, when with_inverted_binding is switched for just cloning the type
        true
    }

    /// Checks that this does not create any constraints.
    pub fn is_empty(&self) -> bool {
        self.types.iter()
            .enumerate()
            .all(|(id, t)| t.strictly_matches(&VariableType::Any(id)))
    }
}

impl Display for TypeConstraints {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let types_str: Vec<String> = self.types.iter().map(|x| x.to_string()).collect();
        write!(f, "[{}]", types_str.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use std::usize;

    use super::*;
    use crate::vtype;

    macro_rules! constaint {
        ( $($x:tt)+ ) => {
            TypeConstraints::from(([$(vtype!($x)),+]).to_vec())
        };
    }

    #[test]
    fn test_macro() {
        let tc = constaint![(Any(0)) (Any(1))];
        assert_eq!(tc.types[0].get_binding(), Some(0));
        assert_eq!(tc.types[1].get_binding(), Some(1));
    }

    #[test]
    fn test_update_binding() {
        let mut tc = constaint![(Any(0)) [(Any(1))] Int (Any(1))];
        tc.set_binding_type(0, vtype!(Pos));
        tc.set_binding_type(1, vtype!(Color));
        tc.set_binding_type(2, vtype!(Int));  // this should do nothing

        assert_eq!(tc.types[0], vtype!(Pos));
        assert_eq!(tc.types[1], vtype!([Color]));
        assert_eq!(tc.types[2], vtype!(Int));
        assert_eq!(tc.types[3], vtype!(Color));
    }

    fn assert_intersection(tc1: TypeConstraints, mut tc2: TypeConstraints, expect: TypeConstraints) {
        let mut tc1_clone = tc1.clone();
        let tc2_clone = tc2.clone();
        assert!(tc1_clone.merge(tc2_clone));
        assert_eq!(tc1_clone, expect);
        // other way around should have a result with same meaning
        assert!(tc2.merge(tc1));
        assert_eq!(tc2, expect);
    }

    #[test]
    fn test_intersect() {
        // basic
        assert_intersection(
            constaint![(Any(1)) (Any(1))],
            constaint![Int (Any(0))],
            constaint![Int Int]);
        assert_intersection(
            constaint![(Any(1)) (Any(1))],
            constaint![(Any(0)) Int],
            constaint![Int Int]);
        // updating binding
        assert_intersection(
            constaint![(Any(1)) (Any(1)) (Any(1))],
            constaint![(Any(1)) (Any(1)) Int],
            constaint![Int Int Int]);
        // bindings in vector
        let mut tc = constaint![[Any(1)] (Any(1))];
        assert!(tc.merge(constaint![[Any(1)] (Any(0))]));
        assert!(tc.at(0).unwrap_depth(1).strictly_matches(&tc.at(1)));
        // complex
        assert_intersection(
            constaint![(Any(1)) [(Any(3))] (Any(2)) (Any(2)) [Int]],
            constaint![(Any(1)) (Any(1)) (Any(2)) (Any(1)) (Any(2))],
            constaint![[Int] [Int] [Int] [Int] [Int]]);
        // unsat
        assert!(!constaint!((Any(1)) (Any(1)) Int Pos).merge(constaint!((Any(0)) (Any(1)) (Any(1)) (Any(0)))));
        // unsat
        assert!(!constaint!([Any(1)] (Any(1))).merge(constaint!((Any(0)) (Any(0)))));
        // simple with random bindings
        let mut tc = constaint!((Any(12)) (Any(9)));
        tc.allocated_vars = 13;
        let mut tc2 = constaint!((Any(7)) (Any(7)));
        tc2.allocated_vars = 13;
        assert!(tc.merge(tc2));
        assert!(tc.at(0).strictly_matches(&tc.at(12)));
        assert!(tc.at(0).strictly_matches(&tc.at(9)));
        assert!(tc.at(0).strictly_matches(&tc.at(1)));
        assert!(tc.at(0).strictly_matches(&tc.at(7)));
    }

    #[test]
    fn test_walk_bindings() {
        // case 1: nothing happens
        let tc = constaint![(Any(0))];
        let out = tc.walk_bindings(VariableType::Any(0));
        assert!(out.strictly_matches(&VariableType::Any(0)));
        // case 2: chain
        let tc = constaint![(Any(1)) (Any(2)) (Any(3))];
        let out = tc.walk_bindings(VariableType::Any(0));
        assert!(out.strictly_matches(&VariableType::Any(3)));
        // case 3: chain with depth
        let tc = constaint![[Any(1)] [Any(2)] [Any(3)]];
        let out = tc.walk_bindings(VariableType::Any(0));
        assert!(out.strictly_matches(&VariableType::Any(3).wrapped_to_depth(3)));
        // case 4: chain ends in constant type
        let tc = constaint![[Any(1)] [Any(2)] [Int]];
        let out = tc.walk_bindings(VariableType::Any(0));
        assert!(out.strictly_matches(&VariableType::Int.wrapped_to_depth(3)));
        // case 5: chain ends in inverted binding
        let tc = constaint![[Any(1)] [Any(2)] [Any(usize::MAX)]];
        let out = tc.walk_bindings(VariableType::Any(0));
        assert!(out.strictly_matches(&VariableType::Any(usize::MAX).wrapped_to_depth(3)));
    }

    #[test]
    fn test_oneway_intersect() {
        // Any(0) Any(-0) | [[Any(-0)]]
        let mut tc1 = constaint![(Any(0)) (Any(usize::MAX))];
        let mut tc2 = constaint![[Any(usize::MAX)]];
        tc1.oneway_intersect(&mut tc2);
        assert!(tc1.at(0).wrapped_to_depth(1).strictly_matches(&tc1.at(1)));
        assert_eq!(tc1.at(0).get_depth(), 0);
        // [Any(-0)] Any(-0) | Any(-1)
        let mut tc1 = constaint![[Any(usize::MAX)] (Any(usize::MAX))];
        let mut tc2 = constaint![(Any(usize::MAX-1))];
        tc1.oneway_intersect(&mut tc2);
        assert!(tc1.at(0).strictly_matches(&tc1.at(1).wrapped_to_depth(1)));
        assert_eq!(tc1.at(0).get_depth(), 1);
        // Any(-0) Any(-0) | Any(-0) Any(-1)
        let mut tc1 = constaint![(Any(usize::MAX)) (Any(usize::MAX))];
        let mut tc2 = constaint![(Any(usize::MAX)) (Any(usize::MAX-1))];
        tc1.oneway_intersect(&mut tc2);
        assert!(tc1.at(0).strictly_matches(&tc1.at(1)));
        assert!(tc1.at(0).strictly_matches(&VariableType::Any(0)));
        // Any(-1) Any(-0) | Any(-0) Any(-1)
        let mut tc1 = constaint![(Any(usize::MAX-1)) (Any(usize::MAX))];
        let mut tc2 = constaint![(Any(usize::MAX)) (Any(usize::MAX-1))];
        tc1.oneway_intersect(&mut tc2);
        assert!(tc1.at(0).strictly_matches(&tc1.at(1)));
        // Any(-0) Any(-0) | Any(-1)
        let mut tc1 = constaint![(Any(usize::MAX)) (Any(usize::MAX))];
        let mut tc2 = constaint![(Any(usize::MAX-1))];
        tc1.oneway_intersect(&mut tc2);
        assert!(tc1.at(0).strictly_matches(&tc1.at(1)));
        assert!(tc1.at(0).get_binding().map_or(false, |b| !VariableType::is_binding_inverted(b)));
        // Any(-0) [Any(-0)] | Any(0)
        let mut tc1 = constaint![(Any(usize::MAX)) [Any(usize::MAX)]];
        tc1.oneway_intersect(&mut constaint![(Any(0))]);
        assert!(tc1.at(0).wrapped_to_depth(1).strictly_matches(&tc1.at(1)));
        // [Any(-0)] | Any(0)
        let mut tc1 = constaint!{[Any(usize::MAX)]};
        tc1.oneway_intersect(&mut constaint![(Any(0))]);
        println!("{tc1}");
        assert_eq!(tc1.at(0).get_depth(), 1);
        assert!(VariableType::is_binding_inverted(tc1.at(0).get_binding().unwrap()));
    }

    #[test]
    fn test_remove_inverted() {
        let mut tc1 = constaint![[Any(usize::MAX)] [Any(usize::MAX)]];
        tc1.remove_inverted();
        assert!(tc1.types.iter().all(|t| t.get_binding().unwrap() < 3));
    }
}
