use std::collections::HashMap;

use crate::translator::{constraints::{Constraints, InferenceConstraints, Interpretation, SequenceConstraints}, error::Location, sequence::Sequence};

use super::{State, StateId, super::{SequenceValue, Word}};

/// Structure for registering sequences, determining their values (method `run`), and infering types
/// or getting interpretations of ambiguous ones (method `get_interpretations`).
/// It is called automaton because of its underlying functionality derived from 
/// finite state automata.
pub struct Automaton {
    states: Vec<State>,
    return_values: HashMap<StateId, SequenceValue>,
    loaded_operations: usize,
    loaded_structures: usize,
    _largest_transition_binding: usize,
}

impl Automaton {
    pub fn new() -> Self {
        Self { states: vec![State::new()], return_values: HashMap::new(), loaded_operations: 0, loaded_structures: 0, _largest_transition_binding: 0 }
    }

    /// Creates a new state without any transitions and returns its id.
    pub fn new_state(&mut self) -> StateId {
        let new_state_id = self.states.len();
        self.states.push(State::new());
        new_state_id
    }

    /// Registers a return value for given sequence.
    /// This function will return `false`, if such sequence is already registered.
    /// _Theoretically speaking, this operation is equivalent to an automata union._
    pub fn register(&mut self, seq: Sequence, seq_value: SequenceValue) -> bool {
        // TODO: sequence refresh_bindings
        let mut cur_state = 0;
        for transition in seq.into_vec() {
            if let Some(b) = transition.get_binding() {
                self._largest_transition_binding = std::cmp::max(self._largest_transition_binding, b);
            }
            let next_state = self.states[cur_state].use_transition(&transition);
            if let Some(n) = next_state {
                cur_state = n;
                continue;
            }
            // if current state does not have this transition
            let new_state = self.new_state();
            self.states[cur_state].add_transition(transition, new_state);
            cur_state = new_state;
        }
        if self.return_values.contains_key(&cur_state) {
            return false;
        }
        if seq_value.is_operation() {
            self.loaded_operations += 1;
        } else {
            self.loaded_structures += 1;
        }
        self.return_values.insert(cur_state, seq_value);
        true
    }

    /// Performs a run of automaton over sequence `seq` and returns its value (if it exists).
    pub fn run(&self, seq: &Vec<Word>) -> Option<SequenceValue> {
        self.run_from(seq, 0, &SequenceConstraints::new(self._largest_transition_binding+1))
    }

    /// Performs a run of automaton over the rest of sequence `seq` from state `cur`.
    fn run_from(&self, seq: &[Word], cur: StateId, constraints: &SequenceConstraints) -> Option<SequenceValue> {
        if seq.is_empty() {
            return self.return_values.get(&cur).cloned();
        }
        let w = &seq[0];
        let rest = &seq[1..];
        if let Some(w_type) = w.get_type() {
            let ts = self.states[cur].get_ordered_transitions(w, constraints);
            for t in ts {
                let mut constraints_clone = constraints.clone();
                if !constraints_clone.intersect_types(w_type, t.get_type()) { continue }
                let next = self.states[cur].use_concrete_transition(t);
                if let Some(s) = self.run_from(rest, next, &constraints_clone) {
                    return Some(s);
                }
            }
        } else if let Some(next) = self.states[cur].use_transition(w) {
            return self.run_from(rest, next, constraints);
        }
        return None;
    }

    pub fn get_interpretations(&self, seq: &Vec<Word>, constraints: Constraints) -> Vec<Interpretation> {
        self.get_interpretations_rec(seq, 0, InferenceConstraints::from(constraints, self._largest_transition_binding))
    }

    fn get_interpretations_rec(&self, seq: &[Word], cur: StateId, constraints: InferenceConstraints) -> Vec<Interpretation> {
        // if we finished processing the sequence
        if seq.is_empty() {
            let Some(sv) = self.return_values.get(&cur) else { return vec![] };
            let ret = sv.get_return_type_new();
            return vec![constraints.get(ret)]
        }
        let w = &seq[0];
        let rest = &seq[1..];
        if let Some(w_type) = w.get_type() {
            // type
            let mut out = vec![];
            for t in self.states[cur].get_type_transitions() {
                let mut constraint_clone = constraints.clone();
                let t_type = t.get_type();
                if !constraint_clone.intersect_types(w_type, t_type) { continue }
                let next = self.states[cur].use_concrete_transition(t);
                out.append(&mut self.get_interpretations_rec(rest, next, constraint_clone));
            }
            out
        } else {
            // keyword
            if let Some(next) = self.states[cur].use_transition(w) {
                self.get_interpretations_rec(rest, next, constraints)
            } else {
                vec![]
            }
        }
    }

    /// Returns all sequences in the given automaton.
    pub fn get_all_sequences(&self) -> Vec<(Sequence,SequenceValue)> {
        self.get_all_sequences_rec(0, &vec![])
    }

    fn get_all_sequences_rec(&self, start: StateId, seq: &Vec<Word>) -> Vec<(Sequence,SequenceValue)> {
        let mut ret = vec![];
        if let Some(r) = self.return_values.get(&start) {
            ret.push((Sequence::from(seq.clone(), Location::default()),r.clone()));
        }
        for (t,new_state) in self.states[start].get_all_transitions() {
            let mut new_seq = seq.clone();
            new_seq.push(t.get().clone());
            ret.append(&mut self.get_all_sequences_rec(*new_state, &new_seq));
        }
        ret
    }

    #[allow(dead_code)]
    /// Returns the number of all registered sequences.
    pub fn get_count(&self) -> usize {
        self.return_values.len()
    }
}

#[cfg(test)]
mod tests {
    use crate::event::{Func, OperationTemplate};
    use crate::translator::constraints::Constraints;
    use crate::translator::constraints::expectation::validate;
    use crate::variable::{Variable, VariableType, VariableValue};
    use std::collections::HashMap;

    use super::Automaton;
    use super::SequenceValue;
    use crate::translator::sequence::Sequence;
    use crate::{context, seq, vtype, exp};
    use crate::event::builtins::*;
    use general::Builtin;

    macro_rules! builtin {
        (($($w:tt)+), $f:expr, $r:expr) => {
            ((seq!($($w)+)), Some($r), $f)
        };

        (($($w:tt)+), $f:expr) => {
            ((seq!($($w)+)), None, $f)
        };
    }

    macro_rules! builtins {
        (
            $(
                ($($w:tt)+) $(=> $r:expr)?, $f:expr
            );* $(;)?
        ) => {
            [
                $(
                    builtin!(($($w)+), $f $(, $r)?)
                ),*
            ]
        };
    }

    macro_rules! expect {
        (
            $(
                ($($w:tt)+) => $r:expr
            );* $(;)?
        ) => {{
            let mut map: HashMap<Sequence, Option<usize>> = HashMap::new();
            $( map.insert(seq!($($w)+), $r); )*
            map
        }}
    }

    // helper builtin function
    fn nop(_context: &mut dyn context::Context, _params: &mut Vec<Variable>) -> Option<VariableValue> {
        None
    }

    fn load_operations(builtins: &[(Sequence, Option<VariableType>, Builtin)]) -> Automaton {
        let mut aut = Automaton::new();
        for (i,(seq,ret,op)) in builtins.into_iter().enumerate() {
            let operation = OperationTemplate::from_builtin(i, seq.clone(), Func::Builtin(*op), ret.clone());
            if !aut.register(seq.clone(), SequenceValue::Operation(operation)) {
                panic!("error: union did not create any new states");
            }
        }
        aut
    }

    fn verify(a: Automaton, expectations: HashMap<Sequence, Option<usize>>) {
        for (seq, val) in expectations {
            let actual_id = match a.run(seq.get()) {
                Some(SequenceValue::Operation(op)) => op.get_id(),
                Some(SequenceValue::Structure(s)) => s.get_id(),
                None => {
                    assert!(val.is_none(), "expected {}, but got none - sequence `{seq}`", val.unwrap());
                    continue;
                }
            };
            let Some(expected_id) = val else {
                panic!("got id `{actual_id}` but expected none - sequence `{seq}`");
            };
            println!("{seq}");
            assert_eq!(actual_id, expected_id, "expected id {expected_id}, but got {actual_id}");
        }
    }

    #[test]
    fn test_automaton_run() {
        let a = load_operations(&builtins!(
                ("a" [Int] "b"), nop;
        ));
        let expectations = expect!(
            ("a" [Int] "b") => Some(0);
            ("a" [Pos] "b") => None;
            ("a" [Int] "c") => None;
        );
        verify(a, expectations);
    }

    #[test]
    fn test_automaton_union() {
        let mut a = load_operations(&builtins!(
                ("a" [Int] "b"), nop;
                ));
        a.register(seq!("a" Pos "c"), SequenceValue::Operation(OperationTemplate::placeholder(1)));
        let expectations = expect!(
            ("a" [Int] "b") => Some(0);
            ("a" Pos "c") => Some(1);
            ("a" Pos "b") => None;
        );
        verify(a, expectations);
    }

    #[test]
    fn test_automaton_priority_choice() {
        let a = load_operations(&builtins!(
                ("a" Int "b"), nop;
                ("a" (Any(0)) "b"), nop;
        ));
        let expectations = expect!(
            ("a" Int "b") => Some(0); // chooses the first one
        );
        verify(a, expectations);
    }

    #[test]
    fn test_automaton_priority_choice_vec() {
        let a = load_operations(&builtins!(
                ("a" [Int] "b"), nop;
                ("a" (Any(0)) "b"), nop;
                ("a" [Any(0)] "b"), nop;
        ));
        let seqs = a.get_all_sequences();
        for (s,v) in seqs {
            println!(" - {s} => {v:?}");
        }
        let expectations = expect!(
            ("a" [Int] "b") => Some(0);
            ("a" Int "b") => Some(1);
            ("a" [Pos] "b") => Some(2);
        );
        verify(a, expectations);
    }

    #[test]
    fn test_automaton_backtrace_small() {
        let a = load_operations(&builtins!(
                ("a" Int "b"), nop;
                ("a" (Any(0)) "c"), nop;
        ));
        let expectations = expect!(
            ("a" Int "c") => Some(1);
        );
        verify(a, expectations);
    }

    #[test]
    fn test_automaton_backtrace_large() {
        let a = load_operations(&builtins!(
                ("a" Int "a" Int "a"), nop;
                ("a" (Any(0)) "a" Pos "a"), nop;
                ("a" (Any(0)) "a" Int "a"), nop;
                ("a" Int "a" (Any(0)) "b"), nop;
                ("a" Int "a" Pos "b"), nop; 
        ));
        let expectations = expect!(
            ("a" Int "a" Int "a") => Some(0);
            ("a" Int "a" Pos "a") => Some(1);
            ("a" Color "a" Int "a") => Some(2);
            ("a" Int "a" Int "b") => Some(3);
            ("a" Int "a" Pos "b") => Some(4);
        );
        verify(a, expectations);
    }

    #[test]
    fn test_get_interpretations() {
        // 1)
        let a = load_operations(&builtins!(
                ("a" (Any(0)) "b"), nop;
                ("a" Int "b"), nop;
                ("a" Pos "b"), nop;
        ));
        let paths = a.get_interpretations(seq!("a" (Any(0)) "b").get(), Constraints::new(1));
        assert_eq!(paths.len(), 3);
        let paths = a.get_interpretations(seq!("a" Int "b").get(), Constraints::new(0));
        assert_eq!(paths.len(), 2);
        let paths = a.get_interpretations(seq!("a" Pos "b").get(), Constraints::new(0));
        assert_eq!(paths.len(), 2);
        // 2)
        let a = load_operations(&builtins!(
                (a Int b Int c), nop;
                (a Int b (Any(1)) c), nop;
                (a Int b Pos c), nop;
                (a Pos b Int c), nop;
                (a Pos b Pos c), nop;
                (a (Any(1)) b (Any(1)) b), nop;
        ));
        let ints = a.get_interpretations(seq!(a (Any(0)) b (Any(0)) c).get(), Constraints::new(1));
        validate(ints, vec![
            exp!((0 == Int)),
            exp!((0 == Int)),
            exp!((0 == Pos)),
        ]);
        // 3)
        let a = load_operations(&builtins!(
                (a [Int] b), nop;
                (a [Pos] b), nop;
                (a [Any(0)] b), nop;
        ));
        let ints = a.get_interpretations(seq!(a (Any(0)) b).get(), Constraints::new(1));
        validate(ints, vec![
            exp!((0 == [Int])),
            exp!((0 == [Pos])),
            exp!(),
        ]);
        // 4)
        let a = load_operations(&builtins!(
                (a [Any(0)] (Any(0))), nop;
        ));
        let ints = a.get_interpretations(seq!(a [Any(0)] (Any(0))).get(), Constraints::new(1));
        validate(ints, vec![ exp!(X), ]);
        // 5)
        let a = load_operations(&builtins!(
                (a [Any(0)] (Any(0))), nop;
                (a [Any(0)] Int), nop;
                (a [Any(0)] Pos), nop;
        ));
        let ints = a.get_interpretations(seq!(a [Any(0)] (Any(0))).get(), Constraints::new(1));
        validate(ints, vec![
            exp!((0 == Int)),
            exp!((0 == Pos)),
            exp!(X),
        ]);
        let ints = a.get_interpretations(seq!(a (Any(0)) (Any(0))).get(), Constraints::new(1));
        assert_eq!(ints.len(), 0);
        let ints = a.get_interpretations(seq!(a [Int] Color).get(), Constraints::new(0));
        assert_eq!(ints.len(), 0);
        // 6)
        let a = load_operations(&builtins!(
                ("a" Int) => VariableType::Int, nop;
                ("a" [Int]) => VariableType::Int, nop;
                ("a" Pos) => VariableType::Pos, nop;
        ));
        let ints = a.get_interpretations(seq!(a (Any(0))).get(), Constraints::new(1));
        validate(ints, vec![
            exp!((0 == Int) => Int),
            exp!((0 == [Int]) => Int),
            exp!((0 == Pos) => Pos),
        ]);
        // 7)
        let a = load_operations(&builtins!(
                ("a" (Any(0))) => VariableType::Any(0), nop;
                ("a" [Int]) => VariableType::Int, nop;
        ));
        let ints = a.get_interpretations(seq!(a [Int]).get(), Constraints::new(0));
        validate(ints, vec![
            exp!(=> [Int]),
            exp!(=> Int),
        ]);
        // 8)
        let a = load_operations(&builtins!(
                ("a" (Any(0))) => VariableType::Any(0), nop;
                ("a" [Int]) => VariableType::Int, nop;
        ));
        let ints = a.get_interpretations(seq!(a [Any(0)]).get(), Constraints::new(1));
        validate(ints, vec![
            exp!((0 == Int) => Int),
            exp!(=> [0]),
        ]);
        // 9)
        let a = load_operations(&builtins!(
                ((Any(0)) (Any(0))) => VariableType::Any(0), nop;
                ((Any(0)) (Any(1))) => VariableType::Any(0), nop;
                ([Any(0)] (Any(0))) => VariableType::Any(0), nop;
        ));
        let x = 2;
        let y = 3;
        let ints = a.get_interpretations(seq!([Any(x)] (Any(y))).get(), Constraints::new(4));
        validate(ints, vec![
            exp!(([2] == 3) => [2]),
            exp!(X => [2]),
            exp!((2 == 3) => 3),
        ]);
        // 9a
        let a = load_operations(&builtins!(
                ((Any(0)) (Any(0))) => vtype!([Any(0)]), nop;
                ((Any(0)) (Any(1))) => VariableType::Int, nop;
                ([Any(0)] (Any(0))) => VariableType::Any(0), nop;
        ));
        let ints = a.get_interpretations(seq!((Any(1)) (Any(0))).get(), Constraints::new(2));
        validate(ints, vec![
            exp!((0 == 1) => [0]),
            exp!(X => Int),
            exp!(([0] == 1) => 0),
        ]);
        // 10)
        let a = load_operations(&builtins!(
                ((Any(0)) (Any(0)) Int), nop;
                ((Any(0)) (Any(0)) (Any(1))), nop;
        ));
        let ints = a.get_interpretations(seq!((Any(0)) (Any(1)) (Any(1))).get(), Constraints::new(2));
        validate(ints, vec![
            exp!((0 == Int)),
            exp!((0 == 1)),
        ]);
        // 11)
        let a = load_operations(&builtins!(
                ([Any(0)]), nop;
        ));
        let ints = a.get_interpretations(seq!((Any(0))).get(), Constraints::new(1));
        assert_eq!(ints.len(), 1);
        assert_eq!(ints[0].constraints.get_type(0).get_binding(), Some(1)); // Any(1) is a fresh variable
        // 12)
        let a = load_operations(&builtins!(
                ((Any(0)) (Any(0)) (Any(1))), nop;
        ));
        let x = 3;
        let y = 5;
        let ints = a.get_interpretations(seq!([Any(y)] (Any(x)) (Any(x))).get(), Constraints::new(6));
        validate(ints, vec![
            exp!((3 == [5])),
        ]);
    }
}
