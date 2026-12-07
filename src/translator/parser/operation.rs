use crate::{event::{Event, OperationTemplate}, translator::{SequenceValue, Signature, ast::{self, EventValue, Range, definition::Statement}, automata::Automaton, constraints::{Constraints, Interpretation}, error::{CompilationError, Warning}, parser::parser::Parser}, variable::VariableType};
use crate::context::Context;

pub type OperationMember = (String, VariableType); // name, type

impl Parser {
    pub fn parse_operation(&mut self, definition: &ast::Definition) -> Result<(), CompilationError> {
        // we have an operation scope already
        let signature = self.parse_signature(&definition.signature)?;
        let var_count = signature.get_var_count();
        let interpretations: Vec<Interpretation>;
        self.context.push_scope(); {
            let members = self.get_operation_member_names(&definition)?;
            self.check_members(&members, definition)?;
            interpretations = self.get_operation_interpretations(definition, None);
        } self.context.pop_scope();

        if interpretations.is_empty() {
            self.warn(Warning::OperationWithoutInterpretation(signature.clone()));
        }
        for i in interpretations {
            self.create_operation_interpretation(&signature, &definition.body.statements, i, var_count);
        }
        Ok(())
    }

    /// Throw compilation error when a variable is used before it is defined (as a member)
    /// The current implementation forbids for a global variable to be firstly used and later
    /// shadowed during the same operation.
    ///
    /// For example:
    /// ```vinx
    /// $x := 1;
    /// do something := {
    ///     process $x; // this should use the global $x
    ///     $x := "hello"; // this shadows $x with a string variable
    /// }
    /// ```
    ///
    /// TODO: this is totally ugly. we should let `check` walk the vars in exprs recursively
    /// TODO: remove this when members are populated in the evaluation
    fn check_members(&self, members: &Vec<String>, definition: &ast::Definition) -> Result<(), CompilationError> {
        let mut defined = vec![false; members.len()];
        let check = |defined: &Vec<bool>, var: &String, range: &Range| {
            if let Some(member_id) = members.iter().position(|x| x == var) {
                if !defined[member_id] {
                    return Err(CompilationError::MemberUsedBeforeDefinition(var.clone(), self.get_location(range)));
                }
            }
            Ok(())
        };
        for stmt in &definition.body.statements {
            let ast::definition::Statement::Event(event) = stmt else {
                panic!("error: unexpected definition in operation")
            };
            match &event.value {
                ast::EventValue::Operation(expr) => {
                    for v in expr.get_vars() {
                        check(&defined, v, &Range::default())?;
                    }
                },
                ast::EventValue::Assignment(assignment) => {
                    for v in assignment.value.0.get_vars() {
                        check(&defined, v, &Range::default())?;
                    }
                    check(&defined, &assignment.name.0, &Range::default())?;
                }
                ast::EventValue::VarDefinition(var_definition) => {
                    if let Some(val) = &var_definition.value {
                        for v in val.get_vars() {
                            check(&defined, v, &Range::default())?;
                        }
                    }
                    let Some(member_id) = members.iter().position(|x| x == &var_definition.name.0) else {
                        panic!("error: variable definition was not noted beforehand: {var_definition:?}");
                    };
                    defined[member_id] = true;
                }
            }
        }
        Ok(())
    }

    pub fn get_operation_members(&mut self, definition: &ast::Definition) -> Result<Vec<String>, CompilationError> {
        let mut out = vec![];
        for stmt in &definition.body.statements {
            let ast::definition::Statement::Event(ast::Event {value: EventValue::VarDefinition(d), ..}) = stmt else {
                continue;
            };
            out.push(d.name.0.clone());
            self.define_variable(d)?;
        }
        Ok(out)
    }

    /// also assign them an id
    /// TODO: do we need the names?
    pub fn get_operation_member_names(&mut self, definition: &ast::Definition) -> Result<Vec<String>, CompilationError> {
        let mut out = vec![];
        for stmt in &definition.body.statements {
            let ast::definition::Statement::Event(ast::Event {value: EventValue::VarDefinition(d), ..}) = stmt else {
                continue;
            };
            let name = d.name.0.clone();
            out.push(name.clone());
            let t = VariableType::Any(self.new_unresolved_variable());
            if !self.context.add_variable(name, t.default()) {
                panic!("error: duplicate member name") // TODO: friendlify
            }
        }
        Ok(out)
    }

    pub fn get_operation_interpretations(&mut self, definition: &ast::Definition, aut: Option<&Automaton>) -> Vec<Interpretation> {
        self.get_operation_interpretations_rec(&definition.body.statements, aut, Constraints::new(self._unresolved_parameter_types), None)
    }


    fn get_operation_interpretations_rec(&mut self, statements: &[Statement], aut: Option<&Automaton>, constraints: Constraints, result: Option<VariableType>) -> Vec<Interpretation> {
        if statements.is_empty() {
            return vec![Interpretation::new(constraints, result)]
        }
        let s = &statements[0];
        let rest = &statements[1..];
        let mut out = vec![];
        for i in self.get_statement_interpretations(s, aut, constraints) {
            out.append(&mut self.get_operation_interpretations_rec(rest, aut, i.constraints, i.result));
        }
        out
    }

    fn get_statement_interpretations(&mut self, s: &Statement, aut: Option<&Automaton>, constraints: Constraints) -> Vec<Interpretation> {
        // TODO TODO TODO: use aut
        let Statement::Event(s) = s else { panic!("error: definition in operation") };
        match &s.value {
            EventValue::Operation(expr) => {
                self.get_expression_interpretations(expr, constraints)
            }
            EventValue::Assignment(assignment) => {
                let Some(v) = self.context.get_variable(&assignment.name.0) else {
                    panic!("error: undeclared var") // TODO: do this check before this function
                };
                let var_type = v.get_type();
                self.get_expression_interpretations(&assignment.value.0, constraints)
                    .into_iter().filter_map(|mut i| {
                        let Some(result) = &i.result else { return None };
                        if i.constraints.intersect_types(&var_type, result) {
                            Some(Interpretation::new(i.constraints, None))
                        } else {
                            None
                        }
                    }).collect()
            }
            EventValue::VarDefinition(var_definition) => {
                let v = self.context.get_variable(&var_definition.name.0).unwrap();
                let mut out: Vec<Interpretation>;
                if let Some(expr) = &var_definition.value {
                    out = self.get_expression_interpretations(expr, constraints);
                } else {
                    let Some(t) = &var_definition.typ else {
                        panic!("error: var definition without type and value");
                    };
                    let Ok(var_type) = self.parse_type(t) else {
                        panic!("error: unknown type {t:?}");
                    };
                    out = vec![Interpretation::new(constraints, Some(var_type))]
                }
                // keep only what matches the type
                if let Some(t) = &var_definition.typ {
                    let Ok(var_type) = self.parse_type(t) else {
                        panic!("error: unknown type {t:?}");
                    };
                    out = out.into_iter().filter_map(|mut i| {
                            let Some(result) = &i.result else { return None };
                            if i.constraints.intersect_types(&var_type, result) {
                                Some(i)
                            } else {
                                None
                            }
                        }).collect()
                }
                let var_type = v.get_type();
                // assign it to the variable
                out.into_iter().filter_map(|mut i| {
                        let Some(result) = &i.result else { return None };
                        if i.constraints.intersect_types(&var_type, result) {
                            Some(Interpretation::new(i.constraints, None))
                        } else {
                            None
                        }
                    }).collect()
            }
        }
    }

    fn create_operation_interpretation(&mut self, signature: &Signature, body: &Vec<Statement>, interpretation: Interpretation, var_count: usize) {
        let op_type = interpretation.result;
        let mut signature = signature.clone();
        signature.swap_types(interpretation.constraints.get_types(var_count));
        self.update_stack_with_signature(&signature);
        let block = self.parse_block(body);
        let Ok(block) = block else {
            block.unwrap_err().print();
            panic!("error: unexpected error when getting operation interpretation");
        };
        self.add_operation(signature, block, op_type, vec![]); // TODO: check success
    }

    pub fn get_members(&self, members: &Vec<String>) -> Vec<OperationMember> {
        members.iter().map(|name| 
            (name.clone(), self.context.get_variable(name).expect(&format!("error: variable `{name}` not found")).get_type()))
            .collect()
    }

    /// Add given operation to the global list and register its signature in the Translator's automaton.
    pub fn add_operation(&mut self, signature: Signature, events: Vec<Event>, result: Option<VariableType>, members: Vec<OperationMember>) -> bool {
        let op_id = self.operations.len();
        let op = OperationTemplate::new(op_id, signature.clone(), events, members, result);
        // println!("adding operation '{signature}' => {op_id} ({})", signature.sequence);
        if !self.automaton.register(signature.sequence, SequenceValue::Operation(op.clone())) {
            return false // TODO: generate warning
        }
        self.operations.push(op);
        true
    }

    // TODO
    // fn deactivate_struct_for_event(&self, event: &mut Operation, structure: Option<StructureId>) {
    //     // if this operation is a method
    //     // and it contains another method
    //     // of this structure: we do not
    //     // have to load the structure
    //     // parameters again
    //     if let Some(structure_id) = structure {
    //         let op = &self.operations[event.get_id()].get();
    //         if let Some(struct_id) = op.method_of() {
    //             if *struct_id == structure_id {
    //                 event.deactivate_struct();
    //             }
    //         }
    //     }
    // }

    /// Update the type of every `signature` parameter on the stack.
    pub fn update_stack_with_signature(&mut self, signature: &Signature) {
        signature.foreach(|p,t| self.context.update_variable(p, t.default()));
    }

    pub fn parse_block(&self, body: &Vec<Statement>) -> Result<Vec<Event>, CompilationError> {
        let mut out = Vec::with_capacity(body.len());
        for s in body {
            let Statement::Event(e) = s else { panic!() };
            out.push(self.parse_event(e)?);
        }
        Ok(out)
    }

    pub fn parse_event(&self, event: &ast::Event) -> Result<Event, CompilationError> {
        match &event.value {
            EventValue::Operation(expr) => Ok(Event::Call(self.parse_expression(expr)?)),
            EventValue::Assignment(assignment) => {
                let expr = self.parse_expression(&assignment.value.0)?;
                let v = assignment.name.0.clone();
                Ok(Event::Assignment(v, expr))
            }
            EventValue::VarDefinition(var_definition) => {
                let var_def = self.get_var_definition(var_definition)?;
                let v = var_definition.name.0.clone();
                Ok(Event::Definition(v, var_def.into_value()))
            }
        }
    }
}
