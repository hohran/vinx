use super::*;

// we omit From<VarDefinition> for Range.
// use From<Event>
#[derive(Debug, Clone)]
pub struct VarDefinition {
    pub name: (String, Range),
    pub typ: Option<Type>,
    pub value: Option<Expr>,
}

// we omit From<Assignment> for Range.
// use From<Event>
#[derive(Debug, Clone)]
pub struct Assignment {
    pub name: (String, Range),
    pub value: (Expr, Range),
}

impl AstBuilder {
    pub fn get_var_definition(&self, node: &Node) -> VarDefinition {
        self.expect_node_kind(node, "var_definition");
        let name_node = node.child_by_field_name("name").unwrap();
        let name = (self.get_variable(&name_node), Range::from(node));
        let typ = node.child_by_field_name("type").map(|type_node|
            self.get_type(&type_node));
        let value = node.child_by_field_name("val").map(|value_node|
            self.get_expr(&value_node));
        VarDefinition { name, value, typ }
    }

    pub fn get_var_assignment(&self, node: &Node) -> Assignment {
        self.expect_node_kind(node, "assignment");
        let name_node = node.child_by_field_name("lhs").unwrap();
        let name = (self.get_variable(&name_node), Range::from(node));
        let value_node = node.child_by_field_name("rhs").unwrap();
        let value = (self.get_expr(&value_node), Range::from(&value_node));
        Assignment { name, value }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::macros::*;

    fn get_var_definition(source_code: &str) -> VarDefinition {
        let AstNode::Event(Event { value: EventValue::VarDefinition(v), range: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        v.clone()
    }

    #[test]
    fn test_var_definition() {
        let v = get_var_definition("$x := do something;");
        assert_eq!(v.name.0, "$x");
        assert!(v.typ.is_none());
        assert!(matches!(v.value, Some(Expr::Call(_))));
        //
        let v = get_var_definition("$y: Int;");
        assert_eq!(v.name.0, "$y");
        assert_eq!(v.typ.unwrap().value, "Int");
        assert!(v.value.is_none());
        //
        let v = get_var_definition("$z: String = \"string\";");
        assert_eq!(v.name.0, "$z");
        assert_eq!(v.typ.unwrap().value, "String");
        assert!(matches!(v.value, Some(Expr::Value(_))));
    }

    fn get_var_assignment(source_code: &str) -> Assignment {
        let AstNode::Event(Event { value: EventValue::Assignment(a), range: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        a.clone()
    }

    #[test]
    fn test_var_assignment() {
        let a = get_var_assignment("$x = do something;");
        assert_eq!(a.name.0, "$x");
        assert!(matches!(a.value.0, Expr::Call(_)));
    }
}
