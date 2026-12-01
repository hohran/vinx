use super::*;
use crate::variable::{Direction, Effect};

type Color = (u8, u8, u8); // TODO: add alpha

type Position = (Box<Expr>,Box<Expr>);

#[derive(Debug, Clone)]
pub enum TermValue {
    Variable(String),
    Number(i64),
    Position(Position),
    Color(Color),
    Effect(Effect),
    Direction(Direction),
    String(String),
    Vector(Vec<Expr>),
    Expression(Box<Expr>),
}

#[derive(Debug, Clone)]
pub struct Term {
    pub value: TermValue,
    pub range: Range,
}

impl Term {
    pub fn constant(value: TermValue) -> Self {
        Self { value, range: Range::default() }
    }

    pub fn get_vars(&self) -> Vec<&String> {
        let mut out = vec![];
        match &self.value {
            TermValue::Variable(v) => out.push(v),
            TermValue::Position((x,y)) => {
                out.append(&mut x.get_vars());
                out.append(&mut y.get_vars());
            },
            TermValue::Vector(exprs) => {
                for e in exprs {
                    out.append(&mut e.get_vars());
                }
            },
            TermValue::Expression(expr) => out.append(&mut expr.get_vars()),
            _ => {}
        }
        out
    }
}

impl AstBuilder {
    pub fn get_term(&self, node: &Node) -> Term {
        self.expect_node_kind(node, "value");
        Term { value: self.get_term_value(node), range: node.into() }
    }

    fn get_term_value(&self, node: &Node) -> TermValue {
        self.expect_node_kind(node, "value");
        let val = node.child(0).unwrap();
        match val.kind() {
            "variable" => TermValue::Variable(self.get_variable(&val)),
            "position" => TermValue::Position(self.get_position(&val)),
            "color" => TermValue::Color(self.get_color(&val)),
            "effect" => TermValue::Effect(self.get_effect(&val)),
            "direction" => TermValue::Direction(self.get_direction(&val)),
            "number" => TermValue::Number(self.get_number(&val)),
            "string" => TermValue::String(self.get_string(&val)),
            "vector" => TermValue::Vector(self.get_vector(&val)),
            "paren" => TermValue::Expression(Box::new(self.get_paren_value(&val))),
            x => panic!("unknown simple value type {x}"),
        }
    }

    pub fn get_variable(&self, node: &Node) -> String {
        self.expect_node_kind(node, "variable");
        self.text(node).to_string()
    }

    fn get_paren_value(&self, node: &Node) -> Expr {
        self.expect_node_kind(node, "paren");
        let val = node.child_by_field_name("value").unwrap();
        self.get_expr(&val)
    }

    fn get_position(&self, node: &Node) -> Position {
        self.expect_node_kind(node, "position");
        let x = node.named_child(0).unwrap();
        let y = node.named_child(1).unwrap();
        (Box::new(self.get_expr(&x)),Box::new(self.get_expr(&y)))
    }

    pub fn get_number(&self, node: &Node) -> i64 {
        self.expect_node_kind(node, "number");
        self.text(&node).parse().expect(&format!("error reading number value of node {}",node.to_string()))
    }

    pub fn get_string(&self, node: &Node) -> String {
        self.expect_node_kind(node, "string");
        let str = self.text(node);
        str[1..str.len()-1].to_string()
    }

    fn get_direction(&self, node: &Node) -> Direction {
        self.expect_node_kind(node, "direction");
        match self.text(&node) {
            "left" => Direction::Left,
            "right" => Direction::Right,
            "up" => Direction::Up,
            "down" => Direction::Down,
            x => panic!("unknown direction type {x}")
        }
    }

    fn get_effect(&self, node: &Node) -> Effect {
        self.expect_node_kind(node, "effect");
        match self.text(&node) {
            "blurred" => Effect::Blur,
            "randomized" => Effect::Random,
            "inversed" => Effect::Inverse,
            x => panic!("unknown effect type {x}")
        }
    }

    fn get_color(&self,node: &Node) -> Color {
        if node.kind() != "color" {
            panic!("expected color");
        }
        let child = node.child(0).unwrap();
        if child.kind() == "color_name" {
            self.get_color_by_name(node)
        } else {
            self.get_color_by_val(node)
        }
    }

    fn get_color_by_name(&self, node: &Node) -> Color {
        match self.text(node) {
            "red" => (255,0,0),
            "green" => (0,255,0),
            "blue" => (0,0,255),
            "yellow" => (255,225,53),
            "black" => (0,0,0),
            "white" => (255,255,255),
            "orange" => (255,165,0),
            "pink" => (255,192,203),
            "purple" => (128,0,128),
            "brown" => (165,42,42),
            "cyan" => (0,255,255),
            x => {
                panic!("error: unknown color name {}",x);
            }
        }
    }

    fn get_color_by_val(&self, node: &Node) -> Color {
        let val = self.text(&node);
        let mut it = val.chars().skip(1); // skip '#'
        let mut r = 0;
        if let Some(c) = it.next() { r = c2i(c)*16; }
        if let Some(c) = it.next() { r += c2i(c); }
        let mut g = 0;
        if let Some(c) = it.next() { g = c2i(c)*16; }
        if let Some(c) = it.next() { g += c2i(c); }
        let mut b = 0;
        if let Some(c) = it.next() { b = c2i(c)*16; }
        if let Some(c) = it.next() { b += c2i(c); }
        (r,g,b)
    }

    fn get_vector(&self, node: &Node) -> Vec<Expr> {
        let mut v = vec![];
        let ignored_node_kinds = ["comment", "[", "]", ","];
        for val in node.children(&mut node.walk()) {
            if ignored_node_kinds.contains(&val.kind()) {
                continue;
            }
            v.push(self.get_expr(&val));
        }
        v
    }
}

/// Convert char to int (for color value resolution).
fn c2i(c: char) -> u8 {
    if c <= '9' {
        (c as u8) - ('0' as u8)
    } else if c <= 'F' {
        (c as u8) - ('A' as u8) + 10
    } else {
        (c as u8) - ('a' as u8) + 10
    }
}

impl From<&Term> for Range {
    fn from(value: &Term) -> Self {
        value.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::macros::*;

    fn get_term(source_code: &str) -> Term {
        let AstNode::Event(Event { value: EventValue::Operation(Expr::Value(v)), range: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        v.clone()
    }

    #[test]
    fn test_term() {
        let t = get_term("1;");
        assert!(matches!(t.value, TermValue::Number(1)));  // pos number
        let t = get_term("-1;");
        assert!(matches!(t.value, TermValue::Number(-1))); // neg number
        //
        let t = get_term("\"a\";");
        let TermValue::String(t) = t.value else { panic!() };
        assert_eq!(t, "a");
        //
        let t = get_term("red;");
        assert!(matches!(t.value, TermValue::Color((255,0,0))));
        let t = get_term("#FFFFFF;");
        assert!(matches!(t.value, TermValue::Color((255,255,255))));
        //
        let t = get_term("(1,2);");
        assert!(matches!(t.value, TermValue::Position(_)));
        //
        let t = get_term("left;");
        assert!(matches!(t.value, TermValue::Direction(Direction::Left)));
        //
        let t = get_term("$a;");
        let TermValue::Variable(t) = t.value else { panic!() };
        assert_eq!(t, "$a");
        //
        let t = get_term("[first thing, second thing, 3 thing];");
        let TermValue::Vector(t) = t.value else { panic!() };
        assert_eq!(t.len(), 3);
    }
}
