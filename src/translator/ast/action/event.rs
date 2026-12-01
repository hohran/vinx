use super::*;

// TODO: move to top level ast folder ... it is not only for actions

#[derive(Debug, Clone)]
pub enum EventValue {
    Operation(Expr),
    Assignment(Assignment),
    VarDefinition(VarDefinition),
}

#[derive(Debug, Clone)]
pub struct Event {
    pub value: EventValue,
    pub range: Range,
}

impl AstBuilder {
    pub fn get_events(&self, node: &Node) -> Vec<Event> {
        self.expect_node_kind(node, "events");
        let mut events = vec![];
        for event in node.children(&mut node.walk()) {
            match event.kind() {
                "comment" | "{" | "}" | ";" => {}
                _ => events.push(self.get_event(&event)),
            }
        }
        events
    }

    pub fn get_event(&self, node: &Node) -> Event {
        self.expect_node_kind(node, "event");
        let child = node.child(0).unwrap();
        let value = match child.kind() {
            "expr" => EventValue::Operation(self.get_expr(&child)),
            "assignment" => EventValue::Assignment(self.get_var_assignment(&child)),
            "var_definition" => EventValue::VarDefinition(self.get_var_definition(&child)),
            x => panic!("error: unexpected node kind for event: `{x}")
        };
        Event { value, range: node.into() }
    }
}

impl From<&Event> for Range {
    fn from(value: &Event) -> Self {
        value.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::macros::*;

    fn get_event(source_code: &str) -> Event {
        let AstNode::Event(e) = &ast!(source_code).nodes[0] else { panic!() };
        e.clone()
    }

    #[test]
    fn test_ast_action() {
        let e = get_event("$x: Int = 1;");
        assert!(matches!(e.value, EventValue::VarDefinition(_)));
        //
        let e = get_event("$positions := [(0,0),(1,1),(2,2)];");
        assert!(matches!(e.value, EventValue::VarDefinition(_)));
        //
        let e = get_event("print $positions one by one;");
        assert!(matches!(e.value, EventValue::Operation(_)));
        //
        let e = get_event("$positions = [(1,1)];");
        assert!(matches!(e.value, EventValue::Assignment(_)));
    }
}
