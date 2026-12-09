use std::{fmt::Display, vec};

use image::Rgb;

use crate::{context, translator::{self, Sequence, SequenceValue, ast::{self, Expr, sequence::Keyword}, constraints::{Constraints, Interpretation}, error::{CompilationError, Location}, word::Word}, variable::{Position, Variable, VariableType, VariableValue}};
use crate::context::Context;

use super::parser::Parser;

#[derive(Clone,PartialEq,Debug)]
pub struct Call {
    pub value: SequenceValue,
    pub params: Vec<Expression>,
}

#[derive(Clone,PartialEq,Debug)]
pub enum Expression {
    Constant(VariableValue),
    Variable(Variable),
    Vector(Vec<Expression>, VariableType),
    Position(Box<Expression>,Box<Expression>),
    Call(Call),
}

impl Parser {
    /// Get expression interpretations: returns the list mapping types of ambiguous parameters (given by TypeConstraints) into the optional expression type.
    pub fn get_expression_interpretations(&self, expr: &ast::Expr, constraints: Constraints) -> Vec<Interpretation> {
        match expr {
            ast::Expr::Value(term) => self.get_term_interpretations(term, constraints),
            ast::Expr::Call(call) => self.get_call_interpretations(call, constraints),
        }
    }

    fn get_term_interpretations(&self, term: &ast::Term, constraints: Constraints) -> Vec<Interpretation> {
        match &term.value {
            ast::TermValue::Direction(_) => vec![Interpretation::new(constraints, Some(VariableType::Direction))],
            ast::TermValue::Number(_) => vec![Interpretation::new(constraints, Some(VariableType::Int))],
            ast::TermValue::Color(_) => vec![Interpretation::new(constraints, Some(VariableType::Color))],
            ast::TermValue::Effect(_) => vec![Interpretation::new(constraints, Some(VariableType::Effect))],
            ast::TermValue::String(_) => vec![Interpretation::new(constraints, Some(VariableType::String))],
            ast::TermValue::Position((x, y)) => {
                let x_ints: Vec<Interpretation> = self.get_expression_interpretations(x, constraints)
                    .into_iter().filter(|i| if let Some(t) = &i.result { t.is_assignable_to(&VariableType::Int) } else { false } )
                    .collect();

                let mut out: Vec<Interpretation> = vec![];
                for i in x_ints {
                    let y_ints: Vec<Interpretation> = self.get_expression_interpretations(y, i.constraints)
                        .into_iter().filter(|i| if let Some(t) = &i.result { t.is_assignable_to(&VariableType::Int) } else { false } )
                        .collect();
                    let mut ints = y_ints.into_iter()
                        .map(|mut i| { i.result = Some(VariableType::Pos); i })
                        .collect();
                    out.append(&mut ints);
                }
                out
            }
            ast::TermValue::Expression(e) => self.get_expression_interpretations(e, constraints),
            ast::TermValue::Variable(name) => {
                match self.context.get_variable(name) {
                    Some(val) => vec![Interpretation::new(constraints, Some(val.get_type()))],
                    None => panic!("error: expected var `{name}` to be defined"), // TODO: friendlify
                }
            }
            ast::TermValue::Vector(exprs) => {
                if exprs.len() == 0 {
                    todo!("empty arrays");
                }

                let first_elem_interpretations: Vec<Interpretation> = self.get_expression_interpretations(&exprs[0], constraints)
                    .into_iter().filter(|i| i.result.is_some())
                    .collect();
                let mut out = vec![];
                for i in first_elem_interpretations {
                    out.append(&mut self.infer_vec_interpretations_rec(i, &exprs[1..]));
                }
                out
            }
        }
    }

    fn infer_vec_interpretations_rec(&self, mut current: Interpretation, exprs: &[Expr]) -> Vec<Interpretation> {
        if exprs.is_empty() {
            // current now holds just the info about the element, so we need to update it to the vector
            current.result = current.result.map(|t| t.wrapped_to_depth(1));
            return vec![current]
        }
        let Some(current_elem_type) = current.result else { panic!() };
        let next_elem_interpretations = self.get_expression_interpretations(&exprs[0], current.constraints);
        let mut out = vec![];
        for mut i in next_elem_interpretations {
            let Some(i_elem) = &i.result else { continue };
            // TODO: not intersect but union / soft intersect
            // FIXME FIXME oh nooo this will be hard... but when we have just a simple type system
            // it acts the same. we need to think whether to have only homovectors
            if !i.constraints.intersect_types(&i_elem, &current_elem_type) { continue } //
            out.append(&mut self.infer_vec_interpretations_rec(i, &exprs[1..]));
        }
        out
    }

    fn get_call_interpretations(&self, call: &ast::Sequence, constraints: Constraints) -> Vec<Interpretation> {
        self.get_call_interpretations_rec(Sequence::new(self.get_location(&call.into())), constraints, call)
    }

    fn get_call_interpretations_rec(&self, mut cur_seq: Sequence, constraints: Constraints, rest: &[ast::sequence::Word]) -> Vec<Interpretation> {
        if rest.is_empty() {
            return self.automaton.get_interpretations(cur_seq.get(), constraints)
        }
        let w = &rest[0];
        match w {
            ast::sequence::Word::Keyword(k) => {
                cur_seq.push(Word::Keyword(k.0.clone()));
                return self.get_call_interpretations_rec(cur_seq, constraints, &rest[1..])
            }
            ast::sequence::Word::Value(term) => {
                let mut out: Vec<Interpretation> = vec![];
                for int in self.get_term_interpretations(term, constraints.clone()) {
                    let Some(t) = &int.result else { continue };
                    let mut seq = cur_seq.clone();
                    seq.push(Word::Type(t.clone()));
                    out.append(&mut self.get_call_interpretations_rec(seq, int.constraints, &rest[1..]));
                }
                out
            }
        }
    }

    pub fn parse_expression(&self, val: &ast::Expr) -> Result<Expression, CompilationError> {
        match val {
            ast::Expr::Call(sequence) =>
                self.parse_call_expression(sequence).map(|call| Expression::Call(call)),
            ast::Expr::Value(term) => 
                self.parse_term_expression(term),
        }
    }

    pub fn parse_term_expression(&self, term: &ast::Term) -> Result<Expression, CompilationError> {
        match &term.value {
            ast::TermValue::Expression(expr) => self.parse_expression(expr),
            ast::TermValue::Variable(name) => {
                let var_value = self.get_variable_value(name, term.into())?;
                Ok(Expression::Variable(Variable::Named(name.clone(), var_value.get_type())))
            }
            ast::TermValue::Number(n) => Ok(Expression::Constant(VariableValue::Int(*n as i32))),
            ast::TermValue::Color(c) => Ok(Expression::Constant(VariableValue::Color(Rgb([c.0,c.1,c.2])))),
            ast::TermValue::Effect(e) => Ok(Expression::Constant(VariableValue::Effect(*e))),
            ast::TermValue::String(s) => Ok(Expression::Constant(VariableValue::String(s.clone()))),
            ast::TermValue::Direction(d) => Ok(Expression::Constant(VariableValue::Direction(*d))),
            ast::TermValue::Position((x, y)) => {
                let x = self.parse_expression(x)?;
                x.expect_type(VariableType::Int)?;
                let y = self.parse_expression(y)?;
                y.expect_type(VariableType::Int)?;
                Ok(Expression::Position(Box::new(x), Box::new(y)))
            }
            ast::TermValue::Vector(values) => {
                let mut v: Vec<Expression> = Vec::new();
                let mut vec_type = VariableType::Any(0);
                if values.is_empty() { panic!("error: empty vector") }
                for expr in values {
                    let elem = self.parse_expression(expr)?;
                    // TODO: when subset types: update this to be the most general type
                    let Some(new_vec_type) = vec_type.intersect(&elem.get_type_unchecked()) else {
                        return Err(CompilationError::HeterogenousVector(v[0].clone(), elem));
                    };
                    vec_type = new_vec_type;
                    v.push(elem);
                }
                Ok(Expression::Vector(v, vec_type))
            }
        }
    }

    pub fn parse_call_expression(&self, seq: &ast::Sequence) -> Result<Call, CompilationError> {
        let mut params = vec![];
        let mut sequence = translator::Sequence::new(self.get_location(&seq.into()));
        for w in seq {
            match &w {
                ast::sequence::Word::Keyword(k) => sequence.push(Word::Keyword(k.0.clone())),
                ast::sequence::Word::Value(v) => {
                    let expr = self.parse_term_expression(v)?;
                    sequence.push(Word::Type(expr.get_type_unchecked()));
                    params.push(expr);
                }
            }
        }
        let sequence = self.get_sequence_value(&sequence)?;
        Ok(Call { value: sequence, params })
    }
}

impl Expression {
    pub fn get_type_unchecked(&self) -> VariableType {
        match self {
            Self::Constant(v) => v.get_type(),
            Self::Vector(_, t) => t.clone(),
            Self::Position(_, _) => VariableType::Pos,
            Self::Variable(var) => var.get_type(),
            Self::Call(c) => c.get_return_type().unwrap(),
        }
    }

    pub fn get_type(&self) -> Option<VariableType> {
        if let Self::Call(c) = self {
            c.get_return_type()
        } else {
            Some(self.get_type_unchecked())
        }
    }

    pub fn expect_type(&self, expected: VariableType) -> Result<(), CompilationError> {
        let t = self.get_type_unchecked();
        if t != expected {
            Err(CompilationError::UnexpectedType(self.to_string(), t, expected, self.get_location()))
        } else {
            Ok(())
        }
    }

    pub fn get_location(&self) -> Location {
        Location::default() // TODO FIXME FIXME FIXME
    }

    // pub fn evaluate(&self, context: &dyn context::Context) -> Option<Variable> {
    //     match self {
    //         Self::Constant(v) => Some(v.to_var()),
    //         Self::Vector(values, _) => {
    //             let mut v: Vec<Variable> = vec![];
    //             for expr in values {
    //                 v.push(expr.evaluate(context).unwrap());
    //             }
    //             Some(Variable::Static(VariableValue::Vec(v)))
    //         }
    //         Self::Position(x, y) => {
    //             let x_var = x.evaluate(context).unwrap();
    //             let y_var = y.evaluate(context).unwrap();
    //             let x = context.get_value(&x_var);
    //             let y = context.get_value(&y_var);
    //             Some(Variable::Static(VariableValue::Pos(Position::new(x.into_int(), y.into_int()))))
    //         }
    //         Self::Variable(var) => Some(var.clone()),
    //         Self::Call(c) => {
    //             c.evaluate(context)
    //         }
    //     }
    // }

    pub fn evaluate_at_compiletime(&self, context: &mut context::Compiletime) -> Option<Variable> {
        match self {
            Self::Constant(v) => Some(v.to_var()),
            Self::Vector(values, _) => {
                let mut v: Vec<VariableValue> = Vec::with_capacity(values.len());
                for expr in values {
                    let var = expr.evaluate_at_compiletime(context).unwrap();
                    v.push(context.get_value(&var).clone());
                }
                Some(Variable::Static(VariableValue::Vec(v)))
            }
            Self::Position(x, y) => {
                let x_var = x.evaluate_at_compiletime(context).unwrap();
                let y_var = y.evaluate_at_compiletime(context).unwrap();
                let x = context.get_value(&x_var);
                let y = context.get_value(&y_var);
                Some(Variable::Static(VariableValue::Pos(Position::new(x.into_int(), y.into_int()))))
            }
            Self::Variable(var) => Some(var.clone()),
            Self::Call(c) => {
                c.evaluate_at_compiletime(context).map(|val| val.to_var())
            }
        }
    }

    pub fn evaluate_at_runtime(&self, context: &mut context::Runtime) -> Option<Variable> {
        match self {
            Self::Constant(v) => Some(v.to_var()),
            Self::Vector(values, _) => {
                let mut v: Vec<VariableValue> = Vec::with_capacity(values.len());
                for expr in values {
                    let var = expr.evaluate_at_runtime(context).unwrap();
                    v.push(context.get_value(&var).clone());
                }
                Some(Variable::Static(VariableValue::Vec(v)))
            }
            Self::Position(x, y) => {
                let x_var = x.evaluate_at_runtime(context).unwrap();
                let y_var = y.evaluate_at_runtime(context).unwrap();
                let x = context.get_value(&x_var);
                let y = context.get_value(&y_var);
                Some(Variable::Static(VariableValue::Pos(Position::new(x.into_int(), y.into_int()))))
            }
            Self::Variable(var) => Some(var.clone()),
            Self::Call(c) => {
                c.evaluate_at_runtime(context).map(|val| val.to_var())
            }
        }
    }
}

impl Display for Expression {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Constant(v) => write!(f, "{v}"),
            Self::Vector(values, _) => {
                write!(f, "[")?;
                for (i,expr) in values.iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{expr}")?;
                }
                write!(f, "]")
            }
            Self::Position(x, y) => write!(f, "({x},{y})"),
            Self::Variable(var) => write!(f, "{var}"),
            Self::Call(c) => write!(f, "{c}"),
        }
    }
}

impl Display for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value.get_signature())
    }
}

impl Call {
    pub fn get_return_type(&self) -> Option<VariableType> {
        let types = self.params.iter().map(|p| p.get_type_unchecked()).collect::<Vec<VariableType>>();
        self.value.get_return_type(&types)
    }

    // pub fn evaluate(&self, operations: &Operations, structures: &Vec<StructureTemplate>, context: &dyn context::Context) -> Option<Variable> {
    //     let params = self.params.iter().map(|expr| expr.evaluate(context).unwrap()).collect();
    //     self.value.evaluate(params, operations, structures, context)
    // }

    pub fn evaluate_at_compiletime(&self, context: &mut context::Compiletime) -> Option<VariableValue> {
        self.value.evaluate_at_compiletime(&self.params, context)
    }

    pub fn evaluate_at_runtime(&self, context: &mut context::Runtime) -> Option<VariableValue> {
        self.value.evaluate_at_runtime(&self.params, context)
    }
}

#[cfg(test)]
mod tests {
    use crate::{event::{Func, OperationTemplate, builtins::Builtin}, translator::{ast::{AstNode, Event, EventValue, macros::ast}, automata::Automaton, constraints::expectation::validate, file_manager::FileManager}};
    use crate::{builtins, vtype, exp};

    use super::*;

    // #[test]
    // fn test_get_term_interpretations() {
    //     let mut parser = Parser::placeholder();
    //     let value = TermValue::Direction(Direction::Up);
    //     let term = Term { value, range: Range::default() };
    //     let ints = parser.get_term_interpretations(&term);
    //     assert_eq!(ints.len(), 1);
    //     let int = &ints[0];
    //     assert_eq!(int.return_type, Some(VariableType::Direction));
    //     assert!(int.constraint.is_empty());
    //     //
    //     let value = TermValue::Number(420);
    //     let term = Term { value, range: Range::default() };
    //     let ints = parser.get_term_interpretations(&term);
    //     assert_eq!(ints.len(), 1);
    //     let int = &ints[0];
    //     assert_eq!(int.return_type, Some(VariableType::Int));
    //     assert!(int.constraint.is_empty());
    //     //
    //     let value = TermValue::String("a".into());
    //     let term = Term { value, range: Range::default() };
    //     let ints = parser.get_term_interpretations(&term);
    //     assert_eq!(ints.len(), 1);
    //     let int = &ints[0];
    //     assert_eq!(int.return_type, Some(VariableType::String));
    //     assert!(int.constraint.is_empty());
    //     //
    //     let value = TermValue::Color((0,0,0));
    //     let term = Term { value, range: Range::default() };
    //     let ints = parser.get_term_interpretations(&term);
    //     assert_eq!(ints.len(), 1);
    //     let int = &ints[0];
    //     assert_eq!(int.return_type, Some(VariableType::Color));
    //     assert!(int.constraint.is_empty());
    // }

    // #[test]
    // fn test_var_interpretations() {
    //     let mut parser = Parser::placeholder();
    //     parser.parse_raw_contents("
    //       $x := 1;
    //       $y := left;
    //       $z := blue;
    //     ".into()).unwrap();
    //     let test_var = |parser: &mut Parser, var: &str, t: VariableType| {
    //         let term = Term { value: TermValue::Variable(var.to_string()), range: Range::default() };
    //         let ints = parser.get_term_interpretations(&term);
    //         assert_eq!(ints.len(), 1);
    //         let int = &ints[0];
    //         assert_eq!(int.return_type, Some(t));
    //         assert!(int.constraint.is_empty());
    //     };
    //
    //     test_var(&mut parser, "$x", VariableType::Int);
    //     test_var(&mut parser, "$y", VariableType::Direction);
    //     test_var(&mut parser, "$z", VariableType::Color);
    //
    //     let t = VariableType::Any(parser.new_unresolved_variable());
    //     parser.context.add_variable("$a".to_string(), t.default());
    //     test_var(&mut parser, "$a", t);
    // }

    // helper builtin function
    fn nop(_context: &mut dyn context::Context, _params: &mut Vec<Variable>) -> Option<VariableValue> {
        None
    }

    fn custom_builtins_parser() -> Parser {
        let mut aut = Automaton::new();

        let builtins: &[(Sequence, Option<VariableType>, Builtin)] = &builtins!(
            ((Any(0))) => VariableType::Any(0), nop;
            (Int plus Int) => VariableType::Int, nop;
            ([Int] plus Int) => vtype!([Int]), nop;
            (top [Any(0)]) => vtype!(Any(0)), nop;
            (shuffle [Any(0)] (Any(0))) => vtype!([Any(0)]), nop;
            (shuffle [Any(0)] [Any(0)]) => vtype!([Any(0)]), nop;
            (evolve Int) => vtype!(Pos), nop;
            (evolve (Any(0))) => vtype!([Any(0)]), nop;
            (devolve [Any(0)]) => vtype!((Any(0))), nop;
            (devolve Pos) => vtype!(Int), nop;
        );
        let mut ops = vec![];
        for (i,(seq,ret,op)) in builtins.into_iter().enumerate() {
            let op = OperationTemplate::from_builtin(i, seq.clone(), Func::Builtin(*op), ret.clone());
            if !aut.register(seq.clone(), SequenceValue::Operation(op.clone())) {
                panic!("error: union did not create any new states");
            }
            ops.push(op);
        }
        Parser::__new(aut, FileManager::placeholder(), ops, vec![])
    }

    fn get_expr(source_code: &str) -> Expr {
        let AstNode::Event(Event { value: EventValue::Operation(expr), range: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        expr.clone()
    }

    fn new_variable(parser: &mut Parser, name: &str) {
        let t = VariableType::Any(parser.new_unresolved_variable());
        assert!(parser.context.add_variable(name.to_string(), t.default()));
    }

    #[test]
    fn test_call_interpretations() {
        let mut parser = custom_builtins_parser();
        let a0 = "$a0";
        let a1 = "$a1";
        new_variable(&mut parser, a0);
        new_variable(&mut parser, a1);
        let constraints = Constraints::new(parser._unresolved_parameter_types);

        let Expr::Call(call) = get_expr("$a0 plus $a1;") else { panic!() };
        let ints = parser.get_call_interpretations(&call, constraints.clone());
        validate(ints, vec![
            exp!((0 == 1 == Int) => Int),
            exp!((0 == [1] == [Int]) => [Int]),
        ]);

        let Expr::Call(call) = get_expr("$a0 plus ($a1 plus (1 plus 2));") else { panic!() };
        let ints = parser.get_call_interpretations(&call, constraints.clone());
        validate(ints, vec![
            exp!((0 == 1 == Int) => Int),
            exp!((0 == [1] == [Int]) => [Int]),
        ]);

        let Expr::Call(call) = get_expr("$a0 plus (top (top $a1));") else { panic!() };
        let ints = parser.get_call_interpretations(&call, constraints.clone());
        validate(ints, vec![
            exp!(([[0]] == 1 == [[Int]]) => Int),
            exp!(([0] == 1 == [[Int]]) => [Int]),
        ]);

        // this is really hard to understand but it should be correct
        let Expr::Call(call) = get_expr("shuffle (devolve $a0) (evolve $a1);") else { panic!() };
        let ints = parser.get_call_interpretations(&call, constraints.clone());
        validate(ints, vec![
            exp!((0 == [[Pos]]) && (1 == Int) => [Pos]),
            exp!((0 == [[1]]) => [1]),
            exp!((0 == [[[1]]]) => [[1]]),
        ]);
    }

    #[test]
    fn test_vec_interpretations() {
        let mut parser = custom_builtins_parser();
        let a0 = "$a0";
        let a1 = "$a1";
        new_variable(&mut parser, a0);
        new_variable(&mut parser, a1);
        let constraints = Constraints::new(parser._unresolved_parameter_types);

        let Expr::Value(v) = get_expr("[1, 2, 3];") else { panic!() };
        let ints = parser.get_term_interpretations(&v, constraints.clone());
        validate(ints, vec![
            exp!(=> [Int]),
        ]);

        let Expr::Value(v) = get_expr("[1, \"a\"];") else { panic!() };
        let ints = parser.get_term_interpretations(&v, constraints.clone());
        validate(ints, vec![ ]); // no ints

        let Expr::Value(v) = get_expr("[1 plus 1, $a0 plus 2, $a1 plus 3];") else { panic!() };
        let ints = parser.get_term_interpretations(&v, constraints.clone());
        validate(ints, vec![
            exp!((0 == 1 == Int) => [Int]),
        ]);

        let Expr::Value(v) = get_expr("[top $a0, $a0 plus $a1, shuffle $a0 $a1];") else { panic!() };
        let ints = parser.get_term_interpretations(&v, constraints.clone());
        validate(ints, vec![
            exp!((0 == [1] == [Int]) => [[Int]]),
        ]);
    }


    #[test]
    fn test_pos_interpretations() {
        let mut parser = custom_builtins_parser();
        let a0 = "$a0";
        let a1 = "$a1";
        new_variable(&mut parser, a0);
        new_variable(&mut parser, a1);
        let constraints = Constraints::new(parser._unresolved_parameter_types);

        let Expr::Value(v) = get_expr("(1,2);") else { panic!() };
        let ints = parser.get_term_interpretations(&v, constraints.clone());
        validate(ints, vec![
            exp!(=> Pos),
        ]);

        let Expr::Value(v) = get_expr("($a0 plus $a1, $a0 plus $a1);") else { panic!() };
        let ints = parser.get_term_interpretations(&v, constraints.clone());
        validate(ints, vec![
            exp!((0 == 1 == Int) => Pos),
        ]);
    }
}
