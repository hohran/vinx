use crate::translator::{Word, automata::transition::Transition, constraints::SequenceConstraints};

pub type StateId = usize;

/// State of a finite machine.
/// Each state is represented all possible transitions from it, and expects to be identified with a number.
///
/// Getting the next state is possible with `get_transition` which looks up the most fitting
/// transition, or if you want to force a certain transition, use `use_transition`.
pub struct State {
    transitions: Vec<(Transition,StateId)>,
}

impl State {
    /// Create new state with no transitions.
    pub fn new() -> Self {
        Self { transitions: vec![] }
    }

    /// Check if state has transition specified by `word`.
    pub fn has_transition(&self, word: &Word) -> bool {
        self.transitions.iter().any(|(t,_)| t.is(word))
    }
    
    /// Add a new transition to state `n`, using `t`.
    /// Prerequisity is that this transition does not exist.
    pub fn add_transition(&mut self, t: Word, s: StateId) {
        assert!(!self.has_transition(&t), "error: transition already exists");
        self.transitions.push((t.into(),s));
    }

    /// Get state for transition defined by `word`, if such transition exists.
    pub fn use_transition(&self, word: &Word) -> Option<StateId> {
        self.transitions.iter()
            .find(|(t,_)| t.is(word))
            .map(|(_,s)| *s)
    }

    /// Use a concrete transition.
    /// It is expected that the constraints are updated to the transition usage. TODO: explain better
    /// Panic, if the transition does not exist.
    pub fn use_concrete_transition(&self, t: &Transition) -> StateId {
        for (t_, state) in &self.transitions {
            if t_.get().strictly_matches(t.get()) {
                return *state;
            }
        }
        panic!("error: no transition {t:?} found");
    }

    /// Get the most fitting next state for `word`, given binding for Any.
    pub fn apply(&self, word: &Word, constraints: &mut SequenceConstraints) -> Option<StateId> {
        if word.is_type() {
            self.get_transition_for_type(word, constraints)
        } else {
            self.use_transition(word)
        }
    }

    /// Get the most fitting next state for a word, which represents variable type
    fn get_transition_for_type(&self, word: &Word, constraints: &mut SequenceConstraints) -> Option<StateId> {
        let Some(wt) = word.get_type() else { panic!("error: expected type word, got `{word}`") };
        let best = self.transitions.iter()
            .filter(|(t,_)| if let Some(tt) = t.get().get_type() { wt.is_assignable_to(&constraints.get_type(tt)) } else { false }) // only type transitions
            .max_by(|(t1,_), (t2,_)| t1.compare_applicability(t2, constraints));
        let Some((t, s)) = best else { return None };
        let tt = t.get_type();
        if !constraints.intersect_types(wt, tt) {
            panic!("error: expected `{wt}` to be assignable to `{tt}`");
        }
        return Some(*s);
    }

    /// Get all transitions possible from this state.
    #[allow(dead_code)]
    pub fn get_all_transitions(&self) -> &Vec<(Transition,StateId)>{
        &self.transitions
    }


    /// Get all transitions from this state, using the word `word`.
    /// Returned transitions are ordered by their applicability.
    pub fn get_ordered_transitions(&self, word: &Word, bind_mapping: &SequenceConstraints) -> Vec<&Transition> {
        let Some(wt) = word.get_type() else { panic!("error: expected type word, got `{word}`") };
        let mut applicable: Vec<&Transition> = self.transitions.iter()
            .filter(|(t,_)| if let Some(tt) = t.get().get_type() { wt.is_assignable_to(tt) } else { false }) // only type transitions
            .map(|(t,_)| t)
            .collect();
        println!(" app: {applicable:?}");
        applicable.sort_by(|t1, t2| t1.compare_applicability(t2, bind_mapping));
        println!(" app: {applicable:?} [SORTED]");
        applicable
        // let mut v = vec![];
        // let mut apps = vec![];
        // for (t,_) in &self.transitions {
        //     if let Some(a) = t.get_applicability(s, bind_mapping) {
        //         let mut i = 0;
        //         for a2 in &apps {
        //             if a > *a2 { break; }
        //             i += 1;
        //         }
        //         apps.insert(i, a);
        //         v.insert(i, t);
        //     }
        // }
        // v
    }

    /// Get all transitions over symbols representing variable types.
    pub fn get_type_transitions(&self) -> Vec<&Transition> {
        self.transitions.iter()
            .filter(|(t,_)| t.is_type())
            .map(|(t,_)| t)
            .collect()
    }
}

// #[cfg(test)]
// mod tests {
//     use crate::{vtype, word};
//     use crate::variable::VariableType;
//
//     use super::*;
//
//     #[test]
//     fn test_get_ordered_transitions() {
//         let mut s = State::new();
//         s.add_transition(word!(Int), 1);
//         s.add_transition(word!(Any(0)), 2);
//         s.add_transition(word!(Pos), 4);
//         let mut bind_mapping = TypeConstraints::new(1);
//         bind_mapping.add_constraint(0, &vtype!(Int));
//         let pos_trans = s.get_ordered_transitions(&word!(Int), &bind_mapping);
//         assert_eq!(pos_trans, [&Transition::from(word!(Int)),&Transition::from(word!(Any(0)))]);
//         bind_mapping = TypeConstraints::new(1);
//         assert!(bind_mapping.add_constraint(0, &vtype!(Pos)));
//         let pos_trans = s.get_ordered_transitions(&word!(Int), &bind_mapping);
//         assert_eq!(pos_trans, [&Transition::from(word!(Int))]);
//     }
// }
