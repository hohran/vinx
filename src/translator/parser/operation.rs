use crate::{event::{Event, OperationTemplate}, translator::{Sequence, SequenceValue, Signature, ast::{self, EventValue, Range, definition::Statement}, automata::Automaton, constraints::{Constraints, Interpretation}, error::{CompilationError, Warning}, parser::parser::Parser, sequence::StructureId}, variable::VariableType};
use crate::context::Context;

pub type OperationMember = (String, VariableType); // name, type

impl Parser {
    pub fn parse_operation(&mut self, definition: &ast::Definition) -> Result<(), CompilationError> {
        // we have an operation scope already
        let signature = self.parse_signature(&definition.signature)?;
        let members = self.get_operation_member_names(&definition)?;
        self.check_members(&members, definition)?;
        let interpretations = self.get_operation_interpretations(definition, None);
        if interpretations.is_empty() {
            self.warn(Warning::OperationWithoutInterpretation(signature.clone()));
        }
        for i in interpretations {
        }
        Ok(())
    }

    //     let (members,interpretations) = self.parse_operation_definition(definition, None)?;
    //     if interpretations.is_empty() {
    //         self.warn(Warning::OperationWithoutInterpretation(signature.clone()));
    //         return Ok(())
    //     }
    //     self.check_members(&members, definition)?;
    //     self.infer_datatypes_from_interpretations(&interpretations, &signature, definition, &members)?;
    //     Ok(())
    // }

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

//     pub fn parse_operation_definition(&mut self, definition: &ast::Definition, aut: Option<&Automaton>, constraints: Constraints) -> Result<Vec<Vec<Interpretation>>, CompilationError> {
//         todo!();
//         let mut interpretations = vec![];
//         for stmt in &definition.body.statements {
//             let mut ints;
//             let ast::definition::Statement::Event(e) = stmt else { panic!("error: definition in operation") };
//             match &e.value {
//                 //     ast::definition::Statement::VarDefinition(var_def) => {
//                 //         let member_id = self.new_unresolved_variable();
//                 //         let member = self.get_var_definition(var_def, Some(member_id))?;
//                 //         let member_type = VariableType::Any(member_id);
//                 //         let member_name = var_def.name.0.to_string();
//                 //
//                 //         // v- allow parameter types to be set explicitly... something like this -v
//                 //         // // we allow a 'redeclaration' of a parameter, only in a sense that we explicitly
//                 //         // // set its type.
//                 //         // //
//                 //         // // this is a valid code, that only specifies the type of $p.
//                 //         // // ```vinx
//                 //         // // move $self by $p := {
//                 //         // //   $p: Pos; ...
//                 //         // // }```
//                 //         // if self.context.add_variable(member_name.clone(), member.get_type().default()) {
//                 //         //     member_names.push(member_name.clone());
//                 //         // } else {
//                 //         //     // TODO: also check that we are only setting a parameter
//                 //         //     if !member.is_type_only() {
//                 //         //         return Err(CompilationError::TemporaryError(format!("duplicate member name in operation definition: {}", member_name)));
//                 //         //     }
//                 //         //     self.resolve_variables(1);
//                 //         // }
//                 //         // ^-----------------------------------------------^
//                 //
//                 //         member_names.push(member_name.clone());
//                 //         // let (value, value_range) = &var_def.value;
//                 //         // let (seq,_) = self.parse_sequence(&value)?;
//                 //         let (seq, _) = member.get_value();
//                 //         ints = self.get_sequence_interpretations(&seq, Some(&member_type), &aut);
//                 //         if !self.context.add_variable(member_name.clone(), member_type.default()) {
//                 //             let first_defined_range = definition.find_variable_definition(&member_name);
//                 //             return Err(CompilationError::DuplicateMemberName(member_name, self.get_location(&var_def.name.1), self.get_location(&first_defined_range)))
//                 //         }
//                 //     }
//                 //     ast::definition::Statement::Assignment(var_def) => {
//                 //         // let member_name = var_def.name.0.to_string();
//                 //         let member_value = self.get_variable_value(&var_def.name)?;
//                 //         let (value,_) = &var_def.value;
//                 //         let (seq,_) = self.parse_sequence(&value)?;
//                 //         ints = self.get_sequence_interpretations(&seq, Some(&member_value.get_type()), &aut);
//                 //     }
//                 //     ast::definition::Statement::Event(e) => {
//                 //         let (seq,_) = self.parse_sequence(&e)?;
//                 //         ints = self.get_sequence_interpretations(&seq, None, &aut);
//                 //     }
//                 EventValue::Operation(expr) => {
//                     let ints = self.get_expression_interpretations(expr, constraints);
//                 }
//                 //     ast::definition::Statement::Definition(_) => panic!("error: nested definition not expected in operation")
//                 // }
//                 // if ints.is_empty() { return Ok((vec![],vec![])) }
//                 // interpretations.push(ints);
//                 EventValue::Assignment(assignment) => {
//                     let var_id = &assignment.name.0;
//                 }
//                 EventValue::VarDefinition(var_definition) => todo!(),
//         }
//     }
//     Ok(interpretations)
// }

    // pub fn get_sequence_interpretations(&self, seq: &Sequence, ret_var: Option<&VariableType>, aut: &Option<&Automaton>) -> Vec<TypeConstraints> {
    //     todo!()
    //     // let ints = self.automaton.get_interpretations_(seq.get(), ret_var.clone(), &self.operations);
    //     // if ints.len() == 0 && let Some(aut) = aut {
    //     //     aut.get_interpretations_(seq.get(), ret_var, &self.operations)
    //     // } else {
    //     //     ints
    //     // }
    // }

    // /// Infer the possible interpretations of operation given by `signature`, events in
    // /// `events_node` and local `members`.
    // /// These interpretations are then stored in the Translator with `add_operation`.
    // pub fn infer_datatypes_from_interpretations(&mut self, interpretations: &Vec<Vec<TypeConstraints>>, signature: &Signature, definition: &ast::Definition, members: &Vec<String>) -> Result<(), CompilationError>{
    //     if interpretations.len() == 0 { return Ok(()); }
    //     self.infer_datatypes_from_interpretations_rec(TypeConstraints::new(self._unresolved_parameter_types), &interpretations, signature, definition, members)?; // FIXME: allocated_vars
    //     self.resolve_variables(signature.params.len()+members.len());
    //     Ok(())
    // }

    // /// Recursively infer the operation interpretations.
    // ///
    // /// `interpretation` holds the current interpretation and `rest` holds the possible
    // /// interpretations for the rest of unprocessed events.
    // /// During one call of this function, one event (its interpretations) is processed, potentially
    // /// generating multiple more interpretations.
    // fn infer_datatypes_from_interpretations_rec(&mut self, interpretation: TypeConstraints, rest: &[Vec<TypeConstraints>], signature: &Signature, definition: &ast::Definition, members: &Vec<String>) -> Result<(), CompilationError> {
    //     if rest.is_empty() { 
    //         self.create_typed_operation(signature, interpretation, definition, members)?;
    //         return Ok(()); 
    //     }
    //     for int in &rest[0] {
    //         todo!();
    //         // if let Some(prod) = interpretation.clone().intersect(int.clone()) { // FIXME: should intersect be used here? it refreshes bindings
    //         //     self.infer_datatypes_from_interpretations_rec(prod, &rest[1..], signature, definition, members)?;
    //         // }
    //     }
    //     Ok(())
    // }

    fn create_operation_interpretation(&mut self, signature: &Signature, interpretation: Interpretation) {
        todo!()
    }
    // /// Create an operation with `signature` based on a `interpretation`.
    // /// Register it in the Translator automaton.
    // fn create_typed_operation(&mut self, signature: &Signature, interpretation: TypeConstraints, definition: &ast::Definition, members: &Vec<String>) -> Result<bool, CompilationError> {
    //     let mut new_signature = signature.clone();
    //     new_signature.swap_types(interpretation.get_types());
    //     self.update_stack_with_signature(&new_signature);
    //     self.update_stack_with_members(new_signature.sequence.get_types().len(), &interpretation, members);
    //     let op_events = self.get_operation_definition(definition, None)?;
    //     Ok(self.add_operation(new_signature, op_events, self.get_members(members)))
    // }

    // fn update_stack_with_members(&mut self, already_set: usize, interpretation: &TypeConstraints, members: &Vec<String>) {
    //     for (i,member) in members.iter().enumerate() {
    //         let index = already_set+i;
    //         let member_type = interpretation.at(index);
    //         self.context.update_variable(member, member_type.default());
    //     }
    // }

    pub fn get_members(&self, members: &Vec<String>) -> Vec<OperationMember> {
        members.iter().map(|name| 
            (name.clone(), self.context.get_variable(name).expect(&format!("error: variable `{name}` not found")).get_type()))
            .collect()
    }

    /// Add given operation to the global list and register its signature in the Translator's automaton.
    pub fn add_operation(&mut self, signature: Signature, events: Vec<Event>, members: Vec<OperationMember>) -> bool {
        let op_id = self.operations.len();
        let mut result = None;
        if !events.is_empty() {
            let last_event = &events[events.len()-1];
            if let Event::Call(event) = last_event {
                result = event.get_type();
            }
        }
        let op = OperationTemplate::new(op_id, signature.clone(), events, members, result);
        // println!("adding operation '{signature}' => {op_id} ({})", signature.sequence);
        if !self.automaton.register(signature.sequence, SequenceValue::Operation(op.clone())) {
            return false // TODO: generate warning
        }
        self.operations.push(op);
        true
    }

    /// Get a list of events and member definitions for an operation definition.
    /// If the operation is a method, `structure` is set with respective id.
    /// 
    /// All parameters of the processed operation must be set to the correct type on the global stack.
    pub fn get_operation_definition(&mut self, definition: &ast::Definition, structure: Option<StructureId>) -> Result<Vec<Event>, CompilationError> {
        todo!();
        // let mut events = vec![];
        // for stmt in &definition.body {
        //     match &stmt.0 {
        //         ast::definition::Statement::Assignment(d) => {
        //             let expr = self.parse_expression(&d.value.0)?;
        //             // TODO: deactivate_struct_for_event
        //             events.push(Event::Assignment(d.name.0.clone(), expr));
        //         }
        //         ast::definition::Statement::VarDefinition(d) => {
        //             let definition = self.get_var_definition(d, None)?;
        //             let expr = definition.get_value();
        //             // TODO: deactivate_struct_for_event
        //             events.push(Event::Assignment(d.name.0.clone(), expr.clone()));
        //         }
        //         ast::definition::Statement::Event(e) => {
        //             let expr = self.parse_expression(&e)?;
        //             // TODO: deactivate_struct_for_event
        //             events.push(Event::Call(expr));
        //         }
        //         ast::definition::Statement::Definition(_) => panic!("error: nested definition not expected in operation")
        //     }
        // }
        // Ok(events)
    }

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
}
