use openidea_plugin::syntax::{
    Fold, FoldKind, Highlight, Symbol, SymbolKind, SyntaxProvider, Token,
};
use openidea_plugin::{Error, Invocation, Plugin, register_plugin};
use std::ops::Range;

#[derive(Default)]
pub struct TribonGml;

impl Plugin for TribonGml {
    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(Error::NotFound(format!("command {id}")))
    }
}

impl SyntaxProvider for TribonGml {
    fn highlights(&mut self, _language: &str, text: &str) -> Vec<Token> {
        lex(text)
            .into_iter()
            .filter_map(|token| {
                token.highlight.map(|kind| Token {
                    range: token.range,
                    kind,
                })
            })
            .collect()
    }

    fn outline(&mut self, _language: &str, text: &str) -> Vec<Symbol> {
        outline(text)
    }

    fn folding(&mut self, _language: &str, text: &str) -> Vec<Fold> {
        folding(text)
    }
}

register_plugin!(TribonGml, syntax);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LexemeKind {
    Word,
    String,
    Comment,
    Punctuation,
    Operator,
    Number,
}

#[derive(Clone, Debug)]
struct Lexeme {
    range: Range<usize>,
    kind: LexemeKind,
    highlight: Option<Highlight>,
}

impl Lexeme {
    fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.range.clone()]
    }
}

fn lex(source: &str) -> Vec<Lexeme> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;

    while at < bytes.len() {
        let start = at;
        let byte = bytes[at];
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }

        let (kind, highlight) = if byte == b'!' {
            at = source[at..]
                .find('\n')
                .map_or(bytes.len(), |offset| at + offset);
            (LexemeKind::Comment, Some(Highlight::Comment))
        } else if byte == b'\'' || byte == b'"' {
            at = string_end(bytes, at, byte);
            (LexemeKind::String, Some(Highlight::String))
        } else if is_word_start(byte) {
            at += 1;
            while at < bytes.len() && is_word_continue(bytes[at]) {
                at += 1;
            }
            let text = &source[start..at];
            let highlight = if is_type(text) {
                Some(Highlight::Type)
            } else if is_logic_word(text) {
                Some(Highlight::Operator)
            } else {
                Some(Highlight::Variable)
            };
            (LexemeKind::Word, highlight)
        } else if byte.is_ascii_digit() {
            at = number_end(bytes, at);
            (LexemeKind::Number, Some(Highlight::Number))
        } else if let Some(operator) = operator_at(&bytes[at..]) {
            at += operator.len();
            (LexemeKind::Operator, Some(Highlight::Operator))
        } else if b",;()".contains(&byte) {
            at += 1;
            (LexemeKind::Punctuation, Some(Highlight::Punctuation))
        } else {
            at += char_len(byte);
            (LexemeKind::Punctuation, Some(Highlight::Punctuation))
        };

        tokens.push(Lexeme {
            range: start..at,
            kind,
            highlight,
        });
    }

    classify_words(source, &mut tokens);
    tokens
}

fn classify_words(source: &str, tokens: &mut [Lexeme]) {
    let starts = statement_starts_map(source, tokens);
    let mut macro_name_pending = false;
    for index in 0..tokens.len() {
        if tokens[index].kind == LexemeKind::Comment {
            continue;
        }
        if tokens[index].text(source) == ";" {
            macro_name_pending = false;
            continue;
        }
        if let Some(statement) = starts.get(&index) {
            macro_name_pending = *statement == Statement::Macro;
            tokens[index].highlight = Some(Highlight::Keyword);
            continue;
        }
        if tokens[index].kind != LexemeKind::Word {
            continue;
        }

        let previous = index.checked_sub(1).map(|i| tokens[i].text(source));
        let next = tokens.get(index + 1).map(|token| token.text(source));
        if previous == Some("/") {
            tokens[index].highlight = Some(Highlight::Attribute);
        } else if next == Some("(") {
            tokens[index].highlight = Some(if is_builtin_function(tokens[index].text(source)) {
                Highlight::Builtin
            } else {
                Highlight::FunctionCall
            });
        } else if macro_name_pending {
            tokens[index].highlight = Some(Highlight::Function);
            macro_name_pending = false;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Statement {
    Macro,
    EndMacro,
    If,
    Else,
    EndIf,
    Loop,
    EndLoop,
    While,
    EndWhile,
    Other,
}

fn statement_starts(source: &str, tokens: &[Lexeme]) -> Vec<(usize, Statement)> {
    let mut starts = Vec::new();
    let mut at_start = true;
    for (index, token) in tokens.iter().enumerate() {
        if token.kind == LexemeKind::Comment {
            continue;
        }
        if token.text(source) == ";" {
            at_start = true;
            continue;
        }
        if at_start {
            if token.kind == LexemeKind::Word && is_statement(token.text(source)) {
                starts.push((index, statement_kind(token.text(source))));
            }
            at_start = false;
        }
    }
    starts
}

fn statement_starts_map(
    source: &str,
    tokens: &[Lexeme],
) -> std::collections::HashMap<usize, Statement> {
    statement_starts(source, tokens).into_iter().collect()
}

fn is_statement(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "ARC"
            | "ASSIGN"
            | "ATTRIBUTE"
            | "CALL"
            | "CHANGEDRAW"
            | "CIRCLE"
            | "COLOUR"
            | "CONE"
            | "CONNECTIONPOINT"
            | "CONTOUR"
            | "CURRENT"
            | "CYLINDER"
            | "DECLARE"
            | "DELAY"
            | "DISTANCE"
            | "DRAWING_NAME"
            | "ELSE"
            | "ENDIF"
            | "ENDLOOP"
            | "ENDMACRO"
            | "ENDWHILE"
            | "EXTRACTION"
            | "GENERALCYLINDER"
            | "GET"
            | "HATCH"
            | "IF"
            | "LAYER"
            | "LINE"
            | "LINETYPE"
            | "LOOP"
            | "MACRO"
            | "NAME"
            | "NOTE"
            | "PARALLELEPIPED"
            | "POINT_2D"
            | "POINT_3D"
            | "POLYGON"
            | "PRESENT"
            | "PUT"
            | "RANGE"
            | "ROTATIONAL"
            | "SPHERESEG"
            | "SPLINE"
            | "SPLIT"
            | "SYMBOL"
            | "TABLE"
            | "TEXT"
            | "TEXTFILE"
            | "TOROID"
            | "VECTOR_2D"
            | "VECTOR_3D"
            | "VMSJOB"
            | "WHILE"
    )
}

fn statement_kind(word: &str) -> Statement {
    match word.to_ascii_uppercase().as_str() {
        "MACRO" => Statement::Macro,
        "ENDMACRO" => Statement::EndMacro,
        "IF" => Statement::If,
        "ELSE" => Statement::Else,
        "ENDIF" => Statement::EndIf,
        "LOOP" => Statement::Loop,
        "ENDLOOP" => Statement::EndLoop,
        "WHILE" => Statement::While,
        "ENDWHILE" => Statement::EndWhile,
        _ => Statement::Other,
    }
}

fn is_type(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "INTEGER"
            | "DECIMAL"
            | "STRING"
            | "POINT_2D"
            | "LINE_2D"
            | "ARC_2D"
            | "CONTOUR_2D"
            | "CIRCLE_2D"
            | "VECTOR_2D"
            | "SPLINE_2D"
            | "TEXTFILE_2D"
            | "TEXT_2D"
            | "SYMBOL_2D"
            | "NOTE_2D"
            | "HATCH_2D"
            | "POINT_3D"
            | "VECTOR_3D"
            | "CONNECTIONPOINT_3D"
            | "CONE_3D"
            | "CYLINDER_3D"
            | "GENERALCYLINDER_3D"
            | "PARALLELEPIPED_3D"
            | "POLYGON_3D"
            | "SPHERESEG_3D"
            | "TOROID_3D"
            | "ROTATIONAL_3D"
            | "RANGE"
            | "EXTRACT"
            | "TABLE"
    )
}

fn is_logic_word(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "AND" | "OR" | "NOT" | "XOR"
    )
}

fn is_builtin_function(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "AB" | "ACOS"
            | "ACOSD"
            | "ASIN"
            | "ASIND"
            | "ATAN"
            | "ATAND"
            | "BYTE"
            | "COS"
            | "COSD"
            | "DEGREE"
            | "INDEX"
            | "LENGTH"
            | "NRCHAR"
            | "SIN"
            | "SIND"
            | "SQRT"
            | "SUBSTR"
            | "TAN"
            | "TAND"
    )
}

fn string_end(bytes: &[u8], mut at: usize, quote: u8) -> usize {
    if bytes.get(at + 1) == Some(&quote) {
        return at + 2;
    }
    at += 1;
    while at < bytes.len() {
        if bytes[at] == quote {
            if bytes.get(at + 1) == Some(&quote) {
                at += 2;
            } else {
                return at + 1;
            }
        } else if bytes[at] == b'\\' {
            at = (at + 2).min(bytes.len());
        } else {
            at += 1;
        }
    }
    at
}

fn number_end(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
    }
    if at < bytes.len() && bytes[at] == b'.' && bytes.get(at + 1).is_some_and(u8::is_ascii_digit) {
        at += 1;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
    }
    if at < bytes.len() && matches!(bytes[at], b'e' | b'E') {
        let exponent = at;
        at += 1;
        if at < bytes.len() && matches!(bytes[at], b'+' | b'-') {
            at += 1;
        }
        let digits = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == digits {
            at = exponent;
        }
    }
    at
}

fn operator_at(rest: &[u8]) -> Option<&'static [u8]> {
    [
        b"**".as_slice(),
        b">=".as_slice(),
        b"<=".as_slice(),
        b"/=".as_slice(),
        b"<>".as_slice(),
        b"!=".as_slice(),
        b"==".as_slice(),
        b"+".as_slice(),
        b"-".as_slice(),
        b"*".as_slice(),
        b"%".as_slice(),
        b"&".as_slice(),
        b"=".as_slice(),
        b">".as_slice(),
        b"<".as_slice(),
    ]
    .into_iter()
    .find(|operator| rest.starts_with(operator))
}

fn is_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_word_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn char_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first < 0xE0 {
        2
    } else if first < 0xF0 {
        3
    } else {
        4
    }
}

fn outline(source: &str) -> Vec<Symbol> {
    let tokens = lex(source);
    let starts = statement_starts(source, &tokens);
    let macro_indices = starts
        .iter()
        .filter(|(_, kind)| *kind == Statement::Macro)
        .map(|(index, _)| *index)
        .collect::<Vec<_>>();
    let mut symbols = Vec::new();

    for (position, &macro_index) in macro_indices.iter().enumerate() {
        let next_macro = macro_indices.get(position + 1).copied();
        let end_macro = starts.iter().find(|(index, kind)| {
            *index > macro_index
                && *kind == Statement::EndMacro
                && next_macro.is_none_or(|next| *index < next)
        });
        let boundary = end_macro.map_or(next_macro.unwrap_or(tokens.len()), |(index, _)| *index);
        let Some(name) = tokens[macro_index + 1..boundary]
            .iter()
            .find(|token| matches!(token.kind, LexemeKind::Word | LexemeKind::String))
        else {
            continue;
        };
        let symbol_name = if name.kind == LexemeKind::String {
            unquote(name.text(source))
        } else {
            name.text(source).to_owned()
        };
        let end = end_macro.map_or_else(
            || next_macro.map_or(source.len(), |next| tokens[next].range.start),
            |(index, _)| statement_end(source, &tokens, *index),
        );
        symbols.push(Symbol {
            name: symbol_name,
            detail: Some("Tribon geometry macro".into()),
            kind: SymbolKind::Macro,
            range: tokens[macro_index].range.start..end,
            name_range: name.range.clone(),
            parent: None,
        });
    }
    symbols
}

fn unquote(literal: &str) -> String {
    let Some(quote) = literal.as_bytes().first().copied() else {
        return literal.to_owned();
    };
    if literal.len() < 2 || literal.as_bytes().last() != Some(&quote) {
        return literal.to_owned();
    }
    let body = &literal[1..literal.len() - 1];
    let escaped = if quote == b'\'' { "''" } else { "\"\"" };
    let plain = (quote as char).to_string();
    body.replace(escaped, &plain)
}

fn statement_end(source: &str, tokens: &[Lexeme], start: usize) -> usize {
    tokens[start..]
        .iter()
        .find(|token| token.text(source) == ";")
        .map_or(source.len(), |token| token.range.end)
}

fn folding(source: &str) -> Vec<Fold> {
    let tokens = lex(source);
    let starts = statement_starts(source, &tokens);
    let mut folds = Vec::new();
    let mut stack: Vec<(Statement, u32)> = Vec::new();
    let mut line = 0u32;
    let mut cursor = 0usize;

    for (index, statement) in starts {
        let offset = tokens[index].range.start;
        line += source[cursor..offset]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count() as u32;
        cursor = offset;
        match statement {
            Statement::Macro | Statement::If | Statement::Loop | Statement::While => {
                stack.push((statement, line));
            }
            Statement::EndMacro | Statement::EndIf | Statement::EndLoop | Statement::EndWhile => {
                let expected = match statement {
                    Statement::EndMacro => Statement::Macro,
                    Statement::EndIf => Statement::If,
                    Statement::EndLoop => Statement::Loop,
                    Statement::EndWhile => Statement::While,
                    _ => unreachable!(),
                };
                if let Some(position) = stack.iter().rposition(|(open, _)| *open == expected) {
                    let (_, start_line) = stack.remove(position);
                    if line > start_line {
                        folds.push(Fold {
                            start_line,
                            end_line: line,
                            kind: FoldKind::Region,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    let mut comment_start = None;
    for (line, text) in source.lines().enumerate() {
        if text.trim_start().starts_with('!') {
            comment_start.get_or_insert(line as u32);
        } else if let Some(start) = comment_start.take() {
            if line as u32 > start + 1 {
                folds.push(Fold {
                    start_line: start,
                    end_line: line as u32 - 1,
                    kind: FoldKind::Comment,
                });
            }
        }
    }
    if let Some(start) = comment_start {
        let end = source.lines().count().saturating_sub(1) as u32;
        if end > start {
            folds.push(Fold {
                start_line: start,
                end_line: end,
                kind: FoldKind::Comment,
            });
        }
    }
    folds.sort_by_key(|fold| (fold.start_line, fold.end_line));
    folds
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "MACRO,LIST;\nDECLARE,N,INTEGER;\nASSIGN,N,14;\nASSIGN,TXT,'A'&'B';\nASSIGN,REM,4%2;\nIF,N>0;\nLOOP,I,1:N;\nPOINT_2D,P1,X+DX,Y;\nCONTOUR,CNT,FRM/LINEEND=P1/LINEEND=P2;\nENDLOOP;\nELSE;\nPUT,'text with ! and ;';\nENDIF;\nENDMACRO;\n";

    #[test]
    fn highlights_statements_attributes_types_and_comments() {
        let tokens = lex(SAMPLE)
            .into_iter()
            .filter_map(|token| {
                token.highlight.map(|kind| Token {
                    range: token.range,
                    kind,
                })
            })
            .collect::<Vec<_>>();
        let kind_at = |needle: &str| {
            let start = SAMPLE.find(needle).unwrap();
            tokens
                .iter()
                .find(|token| token.range.start == start)
                .map(|token| token.kind)
        };
        assert_eq!(kind_at("MACRO"), Some(Highlight::Keyword));
        assert_eq!(kind_at("POINT_2D"), Some(Highlight::Keyword));
        assert_eq!(kind_at("LINEEND"), Some(Highlight::Attribute));
        assert_eq!(kind_at("INTEGER"), Some(Highlight::Type));
        assert_eq!(kind_at("'text with ! and ;'"), Some(Highlight::String));
        assert_eq!(kind_at("%"), Some(Highlight::Operator));
        assert_eq!(kind_at("&"), Some(Highlight::Operator));
        assert!(
            tokens
                .windows(2)
                .all(|pair| pair[0].range.end <= pair[1].range.start)
        );
    }

    #[test]
    fn outline_reports_macro_name_and_extent() {
        let symbols = outline(SAMPLE);
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].name, "LIST");
        assert_eq!(symbols[0].kind, SymbolKind::Macro);
        assert!(SAMPLE[symbols[0].range.clone()].ends_with("ENDMACRO;"));
        assert_eq!(&SAMPLE[symbols[0].name_range.clone()], "LIST");
    }

    #[test]
    fn folds_macro_and_nested_control_blocks() {
        let folds = folding(SAMPLE);
        assert!(folds.contains(&Fold {
            start_line: 0,
            end_line: 13,
            kind: FoldKind::Region
        }));
        assert!(folds.contains(&Fold {
            start_line: 5,
            end_line: 12,
            kind: FoldKind::Region
        }));
        assert!(folds.contains(&Fold {
            start_line: 6,
            end_line: 9,
            kind: FoldKind::Region
        }));
    }

    #[test]
    fn folds_keep_correct_line_numbers_in_large_macros() {
        let body = (0..2048)
            .map(|index| format!("ASSIGN,V{index},0;\n"))
            .collect::<String>();
        let source = format!("MACRO,LARGE;\n{body}IF,A==1;\nASSIGN,B,1;\nENDIF;\nENDMACRO;\n");
        let folds = folding(&source);

        assert!(folds.contains(&Fold {
            start_line: 2049,
            end_line: 2051,
            kind: FoldKind::Region,
        }));
        assert!(folds.contains(&Fold {
            start_line: 0,
            end_line: 2052,
            kind: FoldKind::Region,
        }));
    }

    #[test]
    fn comments_and_strings_do_not_create_statements() {
        let source = "! MACRO,FAKE;\nMACRO,REAL;\nPUT,'ENDMACRO;';\nENDMACRO;\n";
        assert_eq!(outline(source)[0].name, "REAL");
    }

    #[test]
    fn outline_lists_multiple_macros_in_one_source_file() {
        let source = "MACRO,RECPNT,P1,P2;\nCALL,RECTANGLE,P1,P2;\nENDMACRO;\nMACRO,RECTANGLE,P1,P3;\nENDMACRO;\n";
        let symbols = outline(source);
        assert_eq!(
            symbols
                .iter()
                .map(|symbol| symbol.name.as_str())
                .collect::<Vec<_>>(),
            ["RECPNT", "RECTANGLE"]
        );
        assert!(source[symbols[0].range.clone()].ends_with("ENDMACRO;"));
        assert!(source[symbols[1].range.clone()].ends_with("ENDMACRO;"));
    }

    #[test]
    fn real_tribon_forms_support_quoted_macro_names_and_system_functions() {
        let source = "MACRO,'ventduct2';\n! inline-style comment follows statements too\nGET/STRING=('KEY IN NAME OF \\\"COMPONENT\\\" :',COMPNAME);\nASSIGN,WL1,(WW%2-((SIND(AA*0.5))*(SIND(AA*0.5))*2*(RR+WW)))%2;\nASSIGN,HEIGHT,SQRT(X**2+Y**2); ! trailing comment\nASSIGN,TEXT,'#*#' & COMPNAME & '';\nASSIGN,LEN,NRCHAR(TEXT,3);\nIF,STAT==1;\nELSE;\nENDIF;\nENDMACRO;\n";
        let tokens = lex(source)
            .into_iter()
            .filter_map(|token| {
                token.highlight.map(|kind| Token {
                    range: token.range,
                    kind,
                })
            })
            .collect::<Vec<_>>();
        let kind_at = |needle: &str| {
            let start = source.find(needle).unwrap();
            tokens
                .iter()
                .find(|token| token.range.start == start)
                .map(|token| token.kind)
        };

        assert_eq!(outline(source)[0].name, "ventduct2");
        assert_eq!(kind_at("SIND"), Some(Highlight::Builtin));
        assert_eq!(kind_at("SQRT"), Some(Highlight::Builtin));
        assert_eq!(kind_at("NRCHAR"), Some(Highlight::Builtin));
        assert_eq!(kind_at("**"), Some(Highlight::Operator));
        assert_eq!(kind_at("COMPNAME"), Some(Highlight::Variable));
        assert!(
            tokens
                .windows(2)
                .all(|pair| pair[0].range.end <= pair[1].range.start)
        );
    }

    #[test]
    fn empty_strings_and_doubled_quotes_do_not_swallow_following_statements() {
        let source = "MACRO,'QUOTE_TEST';\nASSIGN,EMPTY,'';\nASSIGN,AFTER_EMPTY,1;\nASSIGN,EMBEDDED,'TEXT WITH ''QUOTED'' WORDS';\nASSIGN,AFTER_QUOTE,2;\nENDMACRO;\n";
        let tokens = lex(source);
        let kind_at = |needle: &str| {
            let start = source.find(needle).unwrap();
            tokens
                .iter()
                .find(|token| token.range.start == start)
                .and_then(|token| token.highlight)
        };

        assert_eq!(kind_at("AFTER_EMPTY"), Some(Highlight::Variable));
        assert_eq!(kind_at("AFTER_QUOTE"), Some(Highlight::Variable));
        assert_eq!(kind_at("ENDMACRO"), Some(Highlight::Keyword));
        assert_eq!(outline(source)[0].name, "QUOTE_TEST");
    }

    #[test]
    fn highlights_reference_sheet_operators_and_system_functions() {
        let functions = [
            "AB", "ACOS", "ACOSD", "ASIN", "ASIND", "ATAN", "ATAND", "BYTE", "COS", "COSD",
            "DEGREE", "SIN", "SIND", "SQRT", "TAN", "TAND", "SUBSTR", "LENGTH", "INDEX",
        ];
        let calls = functions
            .iter()
            .map(|function| format!("ASSIGN,R,{function}(X);"))
            .collect::<Vec<_>>()
            .join("\n");
        let source = format!("MACRO,CHECK;\n{calls}\nIF,A AND B OR C XOR NOT D;\nENDMACRO;");
        let tokens = lex(&source);
        for function in functions {
            let start = source.find(&format!(",{function}(")).unwrap() + 1;
            assert!(
                tokens.iter().any(|token| {
                    token.range.start == start && token.highlight == Some(Highlight::Builtin)
                }),
                "{function} should be highlighted as a system function"
            );
        }
        for logic in ["AND", "OR", "XOR", "NOT"] {
            assert!(
                tokens.iter().any(|token| {
                    token.text(&source) == logic && token.highlight == Some(Highlight::Operator)
                }),
                "{logic} should be highlighted as a logical operator"
            );
        }

        let operators = lex("A+B-C&D%E**F==G>H>=I<J<=K*L/M/=N;");
        for operator in [
            "+", "-", "&", "%", "**", "==", ">", ">=", "<", "<=", "*", "/=",
        ] {
            let start = "A+B-C&D%E**F==G>H>=I<J<=K*L/M/=N;".find(operator).unwrap();
            assert!(
                operators.iter().any(|token| {
                    token.range.start == start && token.highlight == Some(Highlight::Operator)
                }),
                "{operator} should be highlighted as an operator"
            );
        }
    }

    #[test]
    fn malformed_and_unicode_input_does_not_panic() {
        for source in [
            "MACRO",
            "! comment",
            "PUT,'unfinished",
            "PUT,'船体';",
            "IF,1=1;",
        ] {
            let _ = lex(source);
            let _ = outline(source);
            let _ = folding(source);
        }
    }
}
