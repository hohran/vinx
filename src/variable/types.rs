use std::fmt::Display;

use crate::{variable::{Column, Row, value::{Position, Rectangle}}, video::Frame};

use super::{Structure, Direction, VariableValue};

/// Create VariableType
///
/// Int -> VariableType::Int
/// String -> VariableType::String
/// ...
/// [Int] -> VariableType::Vec(VariableType::Int)
#[macro_export]
macro_rules! vtype {
    ( [ $($x:tt)+ ] ) => { VariableType::Vec(Box::new($crate::vtype!($($x)+))) };
    ( String ) => { VariableType::String };
    ( Int ) => { VariableType::Int };
    ( Pos ) => { VariableType::Pos };
    ( Color ) => { VariableType::Color };
    ( Direction ) => { VariableType::Direction };
    ( Effect ) => { VariableType::Effect };
    ( Column ) => { VariableType::Column };
    ( Row ) => { VariableType::Row };
    ( Image ) => { VariableType::Image };
    ( Rectangle ) => { VariableType::Rectangle };
    ( Structure($i:expr) ) => { VariableType::Structure($i) };
    ( Any ( $i:expr ) ) => { VariableType::Any($i) };
    ( ( $($x:tt)+ ) ) => { $crate::vtype!($($x)+) };
}

#[derive(Hash,Clone, Debug, Eq)]
pub enum VariableType {
    Int,
    Pos,
    Column,
    Row,
    Color,
    String,
    Effect,
    Direction,
    Rectangle,
    Image,
    Vec(Box<VariableType>),
    Any(usize),
    /// Type for user defined structures
    Structure(usize),
    /// Helper type for structure parsing
    /// Should not appear in actual sequences
    SelfReference,
}

impl Display for VariableType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VariableType::Int => write!(f, "Int"),
            VariableType::Pos => write!(f, "Pos"),
            VariableType::Column => write!(f, "Column"),
            VariableType::Row => write!(f, "Row"),
            VariableType::Color => write!(f, "Color"),
            VariableType::Effect => write!(f, "Effect"),
            VariableType::Direction => write!(f, "Dir"),
            VariableType::String => write!(f, "Str"),
            VariableType::Rectangle => write!(f, "Rectangle"),
            VariableType::Image => write!(f, "Image"),
            VariableType::Any(x) => write!(f, "Any({x})"),
            VariableType::Vec(x) => write!(f, "[{}]",x),
            VariableType::Structure(x) => write!(f, "Structure({})",x),
            VariableType::SelfReference => write!(f, "<self reference>"),
        }
    }
}

impl PartialOrd for VariableType {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        let is_less = self.is_assignable_to(other);
        let is_more = other.is_assignable_to(self);
        match (is_less,is_more) {
            (false,false) => None,
            (false, true) => Some(std::cmp::Ordering::Greater),
            (true, false) => Some(std::cmp::Ordering::Less),
            (true,  true) => Some(std::cmp::Ordering::Equal),
        }
    }
}

// Any is expected to match Any, even if they have a different binding
impl PartialEq for VariableType {
    fn eq(&self, other: &Self) -> bool {
        match (self,other) {
            (VariableType::Structure(x),VariableType::Structure(y)) => x==y,
            (VariableType::Any(_),VariableType::Any(_)) => true,
            (VariableType::Vec(x),VariableType::Vec(y)) => {
                x == y
            }
            (x,y) => std::mem::discriminant(x) == std::mem::discriminant(y),
        }
    }
}

impl VariableType {
    /// Returns whether it contains Any
    /// Int -> false
    /// Any(_) -> true
    /// [Any(_)] -> true
    pub fn is_ambiguous(&self) -> bool {
        match self {
            VariableType::Any(_) => true,
            VariableType::Vec(x) => x.is_ambiguous(),
            _ => false,
        }
    }

    /// Returns default value for given type
    /// * Int -> Int(0)
    /// * Pos -> Pos(0,0)
    pub fn default(&self) -> VariableValue {
        match &self {
            VariableType::Vec(x) => VariableValue::Vec(vec![x.default().to_var()]),
            VariableType::Int => VariableValue::Int(0),
            VariableType::Pos => VariableValue::Pos(Position::default()),
            VariableType::Column => VariableValue::Column(Column::default()),
            VariableType::Row => VariableValue::Row(Row::default()),
            VariableType::Direction => VariableValue::Direction(Direction::Left),
            VariableType::Color => VariableValue::Color([0,0,0].into()),
            VariableType::String => VariableValue::String("".to_string()),
            VariableType::Image => VariableValue::Image(Frame::new(0,0)),
            VariableType::Rectangle => VariableValue::Rectangle(Rectangle::default()),
            VariableType::Effect => VariableValue::Effect(super::Effect::Blur),
            VariableType::Any(x) => VariableValue::Any(*x),
            VariableType::Structure(x) => VariableValue::Structure(Structure::default(*x)),
            VariableType::SelfReference => VariableValue::SelfReference,
        }
    }

    /// * Pos + Int -> None
    /// * Int + Int -> Int
    /// * Any(1) + Int -> Int
    /// * \[Any(1)] + \[\[Int]] -> [[Int]]
    /// * Any(1) + Any(2) -> Any(2)
    /// * Any(1) + \[Any(1)] -> None !!! think about it
    /// * Any(1) + \[Any(2)] -> \[Any(2)] - this is ok, because the vector contains different binding
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        match (self,other) {
            (VariableType::Vec(x), VariableType::Vec(y)) => x.intersect(y).map(|t| VariableType::Vec(Box::new(t))),
            (VariableType::Any(x), t) | (t, VariableType::Any(x)) => {
                if let Some(y) = t.get_binding() {
                    if y == *x && self.get_depth() != other.get_depth() {
                        return None;
                    }
                }
                Some(t.clone())
            },
            _ => {
                if self == other { 
                    Some(self.clone()) 
                } else {
                    None
                }
            },
        }
    }

    /// Check whether self is assignable to other
    /// * Int to Int -> true
    /// * Pos to Any -> true
    /// * Pos to Int -> false
    ///
    /// This function expects the type system to be more complicated
    pub fn is_assignable_to(&self, other: &Self) -> bool {
        if other.get_binding().is_some() {
            return self.get_depth() >= other.get_depth();
        }
        return self == other;
    }

    /// Get binding of ambiguous types
    /// * Any(1) -> 1
    /// * \[\[Any(3)]] -> 3
    /// * Int -> None
    pub fn get_binding(&self) -> Option<usize> {
        match self {
            VariableType::Any(x) => Some(*x),
            VariableType::Vec(x) => x.get_binding(),
            _ => None
        }
    }

    pub fn get_binding_mut(&mut self) -> Option<&mut usize> {
        match self {
            VariableType::Any(x) => Some(x),
            VariableType::Vec(x) => x.get_binding_mut(),
            _ => None
        }
    }

    /// Checks whether one type is identical to other (including the bindings).
    pub fn strictly_matches(&self, other: &Self) -> bool {
        self == other && self.get_binding() == other.get_binding()
    }

    /// * Int -> 0
    /// * \[Pos] -> 1
    pub fn get_depth(&self) -> usize {
        let mut x = self;
        let mut depth = 0;
        while let VariableType::Vec(nx) = x {
            depth += 1;
            x = nx;
        }
        depth
    }

    /// Unwrap this type by `depth`.
    /// * \[Int] - 1 => Int
    /// * \[\[Pos]] - 1 => \[Pos]
    pub fn unwrap_depth(&self, mut depth: usize) -> &Self {
        let mut x = self;
        while depth != 0 {
            let VariableType::Vec(nx) = x else {
                panic!("error: {:?} is not deep enough", self);
            };
            x = nx.as_ref();
            depth -= 1;
        }
        x
    }

    /// Wrap this type to a given `depth`.
    /// * Int + 2 => \[\[Int]]
    pub fn wrap_depth(&mut self, depth: usize) {
        if depth == 0 { return }
        *self = VariableType::Vec(Box::new(self.clone()));
        self.wrap_depth(depth-1);
    }

    /// Wrap this type to a given `depth`.
    /// * Int + 2 => \[\[Int]]
    pub fn wrapped_to_depth(self, depth: usize) -> Self {
        if depth == 0 { return self }
        VariableType::Vec(Box::new(self.wrapped_to_depth(depth-1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_macro() {
        assert_eq!(vtype!(Int), VariableType::Int);
        assert_eq!(vtype!(Pos), VariableType::Pos);
        assert_eq!(vtype!(Any(1)), VariableType::Any(1));
        assert_eq!(vtype!(Any(2)), VariableType::Any(2));
        assert_eq!(vtype!([Any(1)]), VariableType::Vec(Box::new(VariableType::Any(1))));
        assert_eq!(vtype!([[Int]]), VariableType::Vec(Box::new(VariableType::Vec(Box::new(VariableType::Int)))));
    }

    #[test]
    fn test_is_ambiguous() {
        let vt1 = vtype!(Pos);
        let vt2 = vtype!(Int);
        let vt3 = vtype!(Any(1));
        let vt4 = vtype!(Any(2));
        let vt5 = vtype!([Any(1)]);
        let vt6 = vtype!([[Int]]);
        assert!(!vt1.is_ambiguous());
        assert!(!vt2.is_ambiguous());
        assert!(vt3.is_ambiguous());
        assert!(vt4.is_ambiguous());
        assert!(vt5.is_ambiguous());
        assert!(!vt6.is_ambiguous());
    }

    #[test]
    fn test_intersect() {
        let vt1 = vtype!(Pos);
        let vt2 = vtype!(Int);
        let vt3 = vtype!(Any(1));
        let vt4 = vtype!(Any(2));
        let vt5 = vtype!([Any(1)]);
        let vt6 = vtype!([[Int]]);
        // Pos + Int -> None
        assert_eq!(vt1.intersect(&vt2), None);
        // Int + Int -> Int
        assert_eq!(vt2.intersect(&vt2), Some(vtype!(Int)));
        // Any(1) + Int -> Int
        assert_eq!(vt3.intersect(&vt2), Some(vtype!(Int)));
        // [Any(1)] + [[Int]] -> [[Int]]
        assert_eq!(vt5.intersect(&vt6), Some(vtype!([[Int]])));
        // Any(1) + Any(2) -> Any(2)
        assert!(vt3.intersect(&vt4).map_or(false, |t| t.strictly_matches(&vtype!(Any(2)))));
        // Any(1) + [Any(1)] -> None !!! think about it
        assert_eq!(vt3.intersect(&vt5), None);
    }

    #[test]
    fn test_eq() {
        // Int,
        let v1 = vtype!(Int);
        let v2 = vtype!(Int);
        assert_eq!(v1,v2);
        // Pos,
        let v1 = vtype!(Pos);
        let v2 = vtype!(Pos);
        assert_eq!(v1,v2);
        // Color,
        let v1 = vtype!(Color);
        let v2 = vtype!(Color);
        assert_eq!(v1,v2);
        // String,
        let v1 = vtype!(String);
        let v2 = vtype!(String);
        assert_eq!(v1,v2);
        // Effect,
        let v1 = vtype!(Effect);
        let v2 = vtype!(Effect);
        assert_eq!(v1,v2);
        // Direction,
        let v1 = vtype!(Direction);
        let v2 = vtype!(Direction);
        assert_eq!(v1,v2);
        // Vec(Box<VariableType>),
        let v1 = vtype!([[Int]]);
        let v2 = vtype!([[Int]]);
        assert_eq!(v1,v2);
        // Any(usize),
        let v1 = vtype!(Any(1));
        let v2 = vtype!(Any(2));
        assert_eq!(v1,v2);
        // Structure(usize),
        let v1 = vtype!(Structure(1));
        let v2 = vtype!(Structure(1));
        assert_eq!(v1,v2);
        // Any(i) != [Any(i)]
        let v1 = vtype!(Any(1));
        let v2 = vtype!([Any(1)]);
        assert_ne!(v1,v2);
    }

    #[test]
    fn test_strictly_matches() {
        let vt1 = vtype!(Any(1));
        let vt2 = vtype!(Any(2));
        assert!(vt1.strictly_matches(&vt1));
        assert!(!vt1.strictly_matches(&vt2));
    }

    #[test]
    fn test_get_binding() {
        let vt1 = vtype!(Int);
        let vt2 = vtype!(Any(1));
        let vt3 = vtype!([Any(2)]);
        let vt4 = vtype!([Int]);

        assert_eq!(vt1.get_binding(), None);
        assert_eq!(vt2.get_binding(), Some(1));
        assert_eq!(vt3.get_binding(), Some(2));
        assert_eq!(vt4.get_binding(), None);
    }

    // #[test]
    // fn test_set_binding() {
    //     let mut vt1 = vtype!(Int);
    //     let mut vt2 = vtype!(Any(1));
    //     let mut vt3 = vtype!([Any(2)]);
    //     let mut vt4 = vtype!([Int]);
    //
    //     vt1.set_binding(0);
    //     vt2.set_binding(0);
    //     vt3.set_binding(0);
    //     vt4.set_binding(0);
    //
    //     assert_eq!(vt1.get_binding(), None);
    //     assert_eq!(vt2.get_binding(), Some(0));
    //     assert_eq!(vt3.get_binding(), Some(0));
    //     assert_eq!(vt4.get_binding(), None);
    // }

    // #[test]
    // fn test_set_binding_type() {
    //     let mut vt1 = vtype!(Pos);
    //     let mut vt2 = vtype!(Any(1));
    //     let mut vt3 = vtype!(Any(2));
    //     let mut vt4 = vtype!([Any(1)]);
    //
    //     vt1.set_binding_type(1, &vtype!(Int));
    //     vt2.set_binding_type(1, &vtype!(Int));
    //     vt3.set_binding_type(1, &vtype!(Int));
    //     vt4.set_binding_type(1, &vtype!(Int));
    //
    //     assert_eq!(vt1, vtype!(Pos));
    //     assert_eq!(vt2, vtype!(Int));
    //     assert_eq!(vt3, vtype!(Any(2)));
    //     assert_eq!(vt3.get_binding(), Some(2));
    //     assert_eq!(vt4, vtype!([Int]));
    // }

    #[test]
    fn test_get_depth() {
        let vt1 = vtype!(Any(0));
        let vt2 = vtype!([Any(0)]);
        let vt3 = vtype!([[Any(0)]]);
        let vt4 = vtype!([[[Any(0)]]]);
        let vt5 = vtype!([[[Any(1)]]]);
        assert_eq!(vt1.get_depth(), 0);
        assert_eq!(vt2.get_depth(), 1);
        assert_eq!(vt3.get_depth(), 2);
        assert_eq!(vt4.get_depth(), 3);
        assert_eq!(vt5.get_depth(), 3);
    }

    #[test]
    fn test_unwrap_depth() {
        let vt1 = vtype!(Int);
        let vt2 = vtype!([Int]);
        let vt3 = vtype!([[Int]]);
        let vt4 = vtype!([[[Int]]]);
        assert_eq!(vt1.unwrap_depth(0), &vtype!(Int));
        assert_eq!(vt2.unwrap_depth(1), &vtype!(Int));
        assert_eq!(vt3.unwrap_depth(2), &vtype!(Int));
        assert_eq!(vt4.unwrap_depth(3), &vtype!(Int));
    }
}
