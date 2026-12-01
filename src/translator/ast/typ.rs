use super::*;

#[derive(Debug, Clone)]
pub struct Type {
    pub value: String, // type value is Int, String, Image, etc.
    pub depth: usize,
    pub range: Range,
}

impl AstBuilder {
    fn get_type_val(&self, node: &Node) -> String {
        self.expect_node_kind(node, "type_val");
        self.text(node).to_string()
    }

    fn get_nested_type(&self, node: &Node, depth: usize) -> Type {
        self.expect_node_kind(node, "type_nest");
        let child = node.child_by_field_name("type").unwrap();
        self.get_type_with_depth(&child, depth+1)
    }

    fn get_type_with_depth(&self, node: &Node, depth: usize) -> Type {
        self.expect_node_kind(node, "type");
        let child = node.child(0).unwrap();
        if child.kind() == "type_nest" {
            self.get_nested_type(&child, depth)
        } else {
            let value = self.get_type_val(&child);
            Type { value, depth, range: Range::default() }
        }
    }

    pub fn get_type(&self, node: &Node) -> Type {
        let mut t = self.get_type_with_depth(node, 0);
        t.range = node.into();
        t
    }
}

impl From<&Type> for Range {
    fn from(value: &Type) -> Self {
        value.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::macros::*;

    fn get_type(source_code: &str) -> Type {
        let AstNode::Event(Event {value: EventValue::VarDefinition(
                VarDefinition { typ: Some(t), .. }), .. }) = &ast!(source_code).nodes[0] else { panic!() };
        t.clone()
    }

    #[test]
    fn test_type() {
        let t = get_type("$x: Int;");
        assert_eq!(t.value, "Int");
        assert_eq!(t.depth, 0);
        //
        let t = get_type("$x: [[String]];");
        assert_eq!(t.value, "String");
        assert_eq!(t.depth, 2);
    }
}
