use super::*;

#[derive(Debug, Clone)]
pub enum Expr {
    Value(Term),
    Call(Sequence),
}

impl Expr {
    pub fn get_vars(&self) -> Vec<&String> {
        let mut out = vec![];
        match self {
            Expr::Value(term) => out.append(&mut term.get_vars()),
            Expr::Call(words) => {
                for w in words {
                    let sequence::Word::Value(term) = w else { continue };
                    out.append(&mut term.get_vars());
                }
            }
        }
        out
    }
}

impl AstBuilder {
    pub fn get_expr(&self, node: &Node) -> Expr {
        self.expect_node_kind(node, "expr");
        let val = node.child(0).unwrap();
        match val.kind() {
            "value" => Expr::Value(self.get_term(&val)),
            "sequence" => Expr::Call(self.get_sequence(&val)),
            x => {
                panic!("unknown value type {x}");
            }
        }
    }
}

impl From<&Expr> for Range {
    fn from(value: &Expr) -> Self {
        match value {
            Expr::Value(term) => term.into(),
            Expr::Call(items) => items.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::ast::{AstNode, Ast};

    use super::*;
    use super::super::macros::*;

    fn get_expr(source_code: &str) -> Expr {
        let AstNode::Event(Event { value: EventValue::Operation(expr), range: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        expr.clone()
    }

    #[test]
    fn test_expr() {
        let e = get_expr("do something;");
        assert!(matches!(e, Expr::Call(_)));
        //
        let e = get_expr("(((do something)));");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("1;");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("\"a\";");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("red;");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("#FFFFFF;");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("(1,2);");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("left;");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("$a;");
        assert!(matches!(e, Expr::Value(_)));
        //
        let e = get_expr("[first thing, second thing, 3 thing];");
        assert!(matches!(e, Expr::Value(_)));
    }

    // TODO: test expr methods
}
