use std::cmp::Ordering;

use crate::{translator::{Word, constraints::SequenceConstraints}, variable::VariableType};

#[derive(Debug,PartialEq,Eq,Clone)]
pub struct Transition ( Word );

impl From<Word> for Transition {
    fn from(value: Word) -> Self {
        Self(value)
    }
}

impl Transition {
    /// Determine, which of the two transition types is more applicable. 
    /// When both evaluate to the same one, the first provided is selected.
    /// It is expected that both transitions are applicable.
    pub fn compare_applicability(&self, other: &Self, constraints: &SequenceConstraints) -> Ordering {
        let t1 = self .get_type();
        let t2 = other.get_type();
        // concrete transitions are always more applicable than ambiguous ones
        if !t1.is_ambiguous() && t2.is_ambiguous() { return Ordering::Less }
        if !t2.is_ambiguous() && t1.is_ambiguous() { return Ordering::Greater }
        let t1 = constraints.get_type(t1);
        let t2 = constraints.get_type(t2);
        // if t1.is_assignable_to(&t2) {
        //     Ordering::Greater
        // } else {
        //     Ordering::Less
        // }
        let Some(ord) = t1.partial_cmp(&t2) else {
            panic!("transitions of types {t1} and {t2} are not comparable");
        };
        ord
    }

    /// If this transition is Word::Type(t), get the type `t`.
    /// Otherwise panic: you should have checked beforehand.
    pub fn get_type(&self) -> &VariableType {
        self.0.get_type().unwrap()
    }

    /// Checks if the inner word is for type.
    pub fn is_type(&self) -> bool {
        self.0.is_type()
    }

    /// Checks if the word `word` specifies the transition.
    pub fn is(&self, word: &Word) -> bool {
        self.0.strictly_matches(word)
    }

    /// Get the word specifying the transition.
    pub fn get(&self) -> &Word {
        &self.0
    }

    /// Checks if the inner word is an ambiguous type.
    pub fn is_ambiguous(&self) -> bool {
        self.0.is_ambiguous()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{vtype,word};

    #[test]
    fn test_compare_applicability() {
        let t1 = Transition(Word::Type(VariableType::Any(0)));
        let t2 = Transition(Word::Type(VariableType::Int));
        assert_eq!(t1.compare_applicability(&t2, &SequenceConstraints::new(1)), Ordering::Greater);
        assert_eq!(t2.compare_applicability(&t1, &SequenceConstraints::new(1)), Ordering::Less);

        let t1 = Transition(Word::Type(VariableType::Any(0)));
        let t2 = Transition(Word::Type(VariableType::Any(0).wrapped_to_depth(1)));
        assert_eq!(t1.compare_applicability(&t2, &SequenceConstraints::new(1)), Ordering::Greater);
        assert_eq!(t2.compare_applicability(&t1, &SequenceConstraints::new(1)), Ordering::Less);
    }
}

//     #[test]
//     fn test_is_applicable() {
//         // keywords
//         let empty_bind = &TypeConstraints::new(0);
//         assert!(Transition::from(word!("a")).is_applicable(&word!("a"), empty_bind));
//         assert!(!Transition::from(word!("b")).is_applicable(&word!("a"), empty_bind));
//         // types
//         // // without binding
//         let t_int = Transition::from(word!(Int));
//         let t_pos = Transition::from(word!(Pos));
//         let t_vint = Transition::from(word!([Int]));
//         let t_a0 = Transition::from(word!(Any(0)));
//         let t_a1 = Transition::from(word!(Any(1)));
//         let t_a2 = Transition::from(word!(Any(2)));
//         let t_va0 = Transition::from(word!([Any(0)]));
//         assert!(t_int.is_applicable(t_int.get(), empty_bind));
//         assert!(!t_int.is_applicable(t_pos.get(), empty_bind));
//         assert!(!t_int.is_applicable(t_vint.get(), empty_bind));
//         assert!(!t_vint.is_applicable(t_int.get(), empty_bind));
//         assert!(t_vint.is_applicable(t_vint.get(), empty_bind));
//         assert!(!t_pos.is_applicable(t_int.get(), empty_bind));
//         assert!(t_va0.is_applicable(t_vint.get(), empty_bind));
//         assert!(!t_va0.is_applicable(t_int.get(), empty_bind));
//         // // with binding
//         let binding = TypeConstraints::from(vec![
//             vtype!(Int),     // 0 => Int
//             vtype!([Int]),   // 1 => [Int]
//             vtype!(Pos),     // 2 => Pos
//         ]);
//         assert!(t_a0.is_applicable(t_int.get(), &binding));
//         assert!(!t_a1.is_applicable(t_int.get(), &binding));
//         assert!(!t_a2.is_applicable(t_int.get(), &binding));
//         assert!(!t_a0.is_applicable(t_vint.get(), &binding));
//         assert!(t_a1.is_applicable(t_vint.get(), &binding));
//         assert!(t_a2.is_applicable(t_pos.get(), &binding));
//         // Sanity check - binding does not matter with non-ambiguous types
//         assert!(t_int.is_applicable(t_int.get(), &binding));
//         assert!(!t_int.is_applicable(t_pos.get(), &binding));
//         assert!(!t_int.is_applicable(t_vint.get(), &binding));
//         assert!(!t_vint.is_applicable(t_int.get(), &binding));
//         assert!(t_vint.is_applicable(t_vint.get(), &binding));
//         assert!(!t_pos.is_applicable(t_int.get(), &binding));
//         assert!(t_va0.is_applicable(t_vint.get(), &binding));
//         assert!(!t_va0.is_applicable(t_int.get(), &binding));
//     }
//
//     #[test]
//     fn test_get_applicability() {
//         // keywords
//         let empty_bind = &TypeConstraints::new(0);
//         let t_a = Transition::from(word!("a"));
//         let t_b = Transition::from(word!("b"));
//         assert!(t_a.get_applicability(t_a.get(), empty_bind).is_some());
//         assert!(t_a.get_applicability(t_b.get(), empty_bind).is_none());
//         assert!(t_b.get_applicability(t_b.get(), empty_bind).is_some());
//         assert!(t_b.get_applicability(t_a.get(), empty_bind).is_none());
//         // types
//         let t_int = Transition::from(word!(Int));
//         let t_vint = Transition::from(word!([Int]));
//         let t_pos = Transition::from(word!(Pos));
//         let t_a0 = Transition::from(word!(Any(0)));
//         let t_a1 = Transition::from(word!(Any(1)));
//         let t_a2 = Transition::from(word!(Any(2)));
//         let t_a3 = Transition::from(word!(Any(3)));
//         let t_va0 = Transition::from(word!([Any(0)]));
//         let binding = TypeConstraints::from(vec![
//             vtype!(Int),     // 0 => Int
//             vtype!([Int]),   // 1 => [Int]
//             vtype!(Any(0)),  // 2 => Any(0)
//             vtype!([Any(0)]) // 3 => [Any(0)]
//         ]);
//         // check match on identity
//         assert!(t_int.get_applicability(t_int.get(), &binding).is_some());
//         assert!(t_vint.get_applicability(t_vint.get(), &binding).is_some());
//         assert!(t_pos.get_applicability(t_pos.get(), &binding).is_some());
//         // check no match on different
//         assert!(t_int.get_applicability(t_pos.get(), &binding).is_none());
//         assert!(t_int.get_applicability(t_vint.get(), &binding).is_none());
//         assert!(t_vint.get_applicability(t_int.get(), &binding).is_none());
//         assert!(t_vint.get_applicability(t_pos.get(), &binding).is_none());
//         assert!(t_pos.get_applicability(t_int.get(), &binding).is_none());
//         assert!(t_pos.get_applicability(t_vint.get(), &binding).is_none());
//         // check empty binding any match
//         assert!(t_a0.get_applicability(t_int.get(), empty_bind).is_some());
//         assert!(t_a0.get_applicability(t_vint.get(), empty_bind).is_some());
//         assert!(t_a0.get_applicability(t_pos.get(), empty_bind).is_some());
//         assert!(t_a1.get_applicability(t_int.get(), empty_bind).is_some());
//         assert!(t_a1.get_applicability(t_vint.get(), empty_bind).is_some());
//         assert!(t_a1.get_applicability(t_pos.get(), empty_bind).is_some());
//         assert!(t_va0.get_applicability(t_vint.get(), empty_bind).is_some());
//         assert!(t_va0.get_applicability(t_int.get(), empty_bind).is_none());
//         assert!(t_va0.get_applicability(t_pos.get(), empty_bind).is_none());
//         // any with binding
//         assert!(t_a0.get_applicability(t_int.get(), &binding).is_some());
//         assert!(t_a0.get_applicability(t_vint.get(), &binding).is_none());
//         assert!(t_a0.get_applicability(t_pos.get(), &binding).is_none());
//         assert!(t_a1.get_applicability(t_int.get(), &binding).is_none());
//         assert!(t_a1.get_applicability(t_vint.get(), &binding).is_some());
//         assert!(t_a1.get_applicability(t_pos.get(), &binding).is_none());
//         assert!(t_va0.get_applicability(t_int.get(), &binding).is_none());
//         assert!(t_va0.get_applicability(t_vint.get(), &binding).is_some());
//         assert!(t_va0.get_applicability(t_pos.get(), &binding).is_none());
//         // ordering
//         let int_int = t_int.get_applicability(t_int.get(), &binding).unwrap();
//         let aint_int = t_a0.get_applicability(t_int.get(), &binding).unwrap();
//         let a_int = t_a2.get_applicability(t_int.get(), &binding).unwrap();
//         let aa_vint = t_a2.get_applicability(t_vint.get(), &binding).unwrap();
//         let ava_vint = t_a3.get_applicability(t_vint.get(), &binding).unwrap();
//         let va_vint = t_va0.get_applicability(t_vint.get(), &binding).unwrap();
//         assert!(int_int > aint_int);
//         assert!(int_int > a_int);
//         assert!(aint_int > a_int);
//         assert!(va_vint > aa_vint);
//         assert!(va_vint > ava_vint);
//         assert!(ava_vint > aa_vint);
//     }
// }
