use super::*;

#[derive(Debug, Clone)]
pub enum Statement {
    Event(Event),
    Definition(Definition),
}

#[derive(Debug, Clone)]
pub struct Body {
    pub statements: Vec<Statement>,
    pub range: Range
}

#[derive(Debug, Clone)]
pub struct Definition {
    pub signature: Signature,
    pub body: Body,
}

impl Definition {
    pub fn find_variable_definition(&self, name: &str) -> Range {
        for (w, r) in &self.signature {
            let param = match w {
                super::signature::Word::Variable(name) => name,
                super::signature::Word::Iterator(it) => &it.0,
                _ => continue,
            };
            if param == name {
                return r.clone();
            }
        }
        for stmt in &self.body.statements {
            let Statement::Event(Event { value: EventValue::VarDefinition(d), range: _ }) = stmt else { continue; };
            if &d.name.0 == name {
                return d.name.1.clone();
            }
        }
        panic!("could not find variable definition for `{name}`");
    }

    pub fn find_nth_method(&self, i: usize) -> &Definition {
        let Statement::Definition(method) = &self.body.statements
            .iter()
            .filter(|s| matches!(s, Statement::Definition(_)))
            .skip(i)
            .next()
            .expect(&format!("error: definition `{:?}` does not have {i} methods", self.signature.iter().map(|(w,_)| w).collect::<Vec<_>>()))
            else {
                panic!("error: failed to retrieve a method")
            };
        method
    }
}

impl AstBuilder {
    pub fn get_definition(&self, node: &Node) -> Definition {
        self.expect_node_kind(node, "definition");
        let signature = self.get_signature(&node.child_by_field_name("signature").unwrap());
        let body = self.get_body(&node.child_by_field_name("body").unwrap());
        Definition { signature, body }
    }

    fn get_body(&self, node: &Node) -> Body {
        self.expect_node_kind(node, "definition_body");
        let mut statements = vec![];
        for s in node.children(&mut node.walk()) {
            match s.kind() {
                "comment" | "{" | "}" | ";" => {}
                "definition" => statements.push(Statement::Definition(self.get_definition(&s))),
                "event" => statements.push(Statement::Event(self.get_event(&s))),
                x => panic!("error: unexpected node kind for definition body: `{x}")
            }
        }
        Body { statements, range: node.into() }
    }
}

impl From<&Statement> for Range {
    fn from(value: &Statement) -> Self {
        match value {
            Statement::Event(event) => event.into(),
            Statement::Definition(definition) => definition.into()
        }
    }
}

impl From<&Body> for Range {
    fn from(value: &Body) -> Self {
        value.range
    }
}

impl From<&Definition> for Range {
    fn from(value: &Definition) -> Self {
        let signature_range = Range::from(&value.signature);
        let body_range = value.body.range;
        Self::new(*signature_range.start_point(), *body_range.end_point())
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::ast::{AstNode, Ast};

    use super::*;
    use super::super::macros::*;

    fn get_definition(source_code: &str) -> Definition {
        let AstNode::Definition(def) = &ast!(source_code).nodes[0] else { panic!() };
        def.clone()
    }

    #[test]
    fn test_definition() {
        let def = get_definition("definition := do something;");
        assert_eq!(def.signature.len(), 1);
        assert_eq!(def.body.statements.len(), 1);
        //
        let def = get_definition("definition using $x with $y := { process $x; process $y; }");
        assert_eq!(def.signature.len(), 5);
        assert_eq!(def.body.statements.len(), 2);
        //
        let def = get_definition("structure := { $x := 1; method of $self := print $x; change number with $value := $x = 1; }");
        assert_eq!(def.signature.len(), 1);
        assert_eq!(def.body.statements.len(), 3);
    }

    fn get_body(source_code: &str) -> Body {
        let AstNode::Definition(def) = &ast!(source_code).nodes[0] else { panic!() };
        def.body.clone()
    }

    #[test]
    fn test_body() {
        let body = get_body("
            structure := { 
                $x := 1; 
                method of $self := print $x; 
                change $self number with $value := $x = 1;
            }");
        let body_events = body.statements.iter().filter(|s| matches!(s, Statement::Event(_))).count();
        assert_eq!(body_events, 1);
        let body_defs = body.statements.iter().filter(|s| matches!(s, Statement::Definition(_))).count();
        assert_eq!(body_defs, 2);
    }

    // TODO: test definition methods
}
