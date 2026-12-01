use crate::translator::ast::sequence::Keyword;

use super::*;

pub type Iterator = (String, bool); // variable name, is_main

#[derive(Debug, Clone)]
pub enum Word {
    Keyword(Keyword),
    Variable(String),
    Iterator(Iterator),
}

// NOTE: range of signature can be derived from its words
pub type Signature = Vec<(Word, Range)>;

impl AstBuilder {
    pub fn get_signature(&self, node: &Node) -> Signature {
        self.expect_node_kind(node, "signature");
        let mut sign = vec![];
        for word in node.children(&mut node.walk()) {
            match word.kind() {
                "comment" => {}
                "keyword" => sign.push((Word::Keyword(self.get_keyword(&word)), Range::from(&word))),
                "variable" => sign.push((Word::Variable(self.get_variable(&word)), Range::from(&word))),
                "iterator" => sign.push((Word::Iterator(self.get_iterator(&word)), Range::from(&word))),
                "ERROR" => { // TODO: what to do with errors?
                    if self.text(&word) == "=" {
                        panic!("{}:{}:{}: tried to do assignment in var decl.", self.filename, word.range().start_point.row, word.range().start_point.column);
                    }
                    panic!("i dont know the reason for this error: {word:?}");
                }
                x => panic!("error: unexpected node kind in signature {word:?}: {x}"),
            }
        }
        sign
    }

    pub fn get_iterator(&self, node: &Node) -> Iterator {
        self.expect_node_kind(node, "iterator");
        let var = self.get_variable(&node.child_by_field_name("variable").unwrap());
        let is_main = node.child_by_field_name("main").is_some();
        (var, is_main)
    }
}

impl From<&Signature> for Range {
    fn from(value: &Signature) -> Self {
        assert!(value.len() > 0);
        let start = value[0].1.start_point();
        let end = value[value.len()-1].1.end_point();
        Self::new(*start, *end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::macros::*;

    fn get_signature(source_code: &str) -> Signature {
        let AstNode::Definition(Definition { signature, body: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        signature.clone()
    }

    #[test]
    fn test_signature() {
        let s = get_signature("process $x := { do something; do another thing; }");
        assert_eq!(s.len(), 2);
        assert!(matches!(s[..], [(Word::Keyword(_), _), (Word::Variable(_), _)]));
        //
        let s = get_signature("process [$x] [$y*] := { do something; do another thing; }");
        assert_eq!(s.len(), 3);
        assert!(matches!(s[..], [(Word::Keyword(_), _), (Word::Iterator((_, false)), _), (Word::Iterator((_, true)), _)]));
    }
}
