use super::*;

pub type Keyword = (String, Range);
#[derive(Debug, Clone)]
pub enum Word {
    Keyword(Keyword),
    Value(Term)
}

pub type Sequence = Vec<Word>;

impl AstBuilder {
    pub fn get_sequence(&self, node: &Node) -> Sequence {
        self.expect_node_kind(node, "sequence");
        let mut seq = vec![];
        for word in node.children(&mut node.walk()) {
            match word.kind() {
                "comment" => continue,
                "keyword" => seq.push(Word::Keyword(self.get_keyword(&word))),
                "value" => seq.push(Word::Value(self.get_term(&word))),
                x => panic!("error: unexpected node kind in sequence {node:?}: {x}"),
            }
        }
        seq
    }

    pub fn get_keyword(&self, node: &Node) -> Keyword {
        self.expect_node_kind(node, "keyword");
        let value = self.text(node).to_string();
        let range = node.into();
        (value, range)
    }
}

impl From<&Word> for Range {
    fn from(value: &Word) -> Self {
        match value {
            Word::Keyword((_, range)) => *range,
            Word::Value(term) => term.into(),
        }
    }
}

impl From<&Sequence> for Range {
    fn from(value: &Sequence) -> Self {
        assert!(value.len() > 0);
        let first_word_range = Range::from(&value[0]);
        let last_word_range = Range::from(&value[value.len()-1]);
        Self::new(*first_word_range.start_point(), *last_word_range.end_point())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::macros::*;

    fn get_sequence(source_code: &str) -> Sequence {
        let AstNode::Event(Event { value: EventValue::Operation(Expr::Call(seq)), range: _ }) = &ast!(source_code).nodes[0] else { panic!() };
        seq.clone()
    }

    #[test]
    fn test_sequence() {
        let s = get_sequence("process $x;");
        assert_eq!(s.len(), 2);
        assert!(matches!(s[..], [Word::Keyword(_), Word::Value(_)]));
        //
        let s = get_sequence("draw red (10,10);");
        assert_eq!(s.len(), 3);
        assert!(matches!(s[..], [Word::Keyword(_), Word::Value(_), Word::Value(_)]));
    }
}
