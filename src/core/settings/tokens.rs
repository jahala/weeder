//! Settings written with brackets and braces: JSON, TOML, and a settings script.

use crate::core::classify::Lang;
use crate::core::settings::{is_number, opened, truth, Entry, File, Stated, Syntax};

/// One token of a settings line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Token {
    /// A bare word: a key, a truth value, a name a value is built from.
    Word(String),
    /// A quoted string, without its quotes.
    Text(String),
    /// Anything else, which is what says where a value begins and ends.
    Punct(char),
}

/// The tokens of one line. The comments are gone before this is called, except
/// in the formats weeder's scan has no dialect for, whose marks are handed in
/// here so that a `#` outside a string still ends the line.
pub(super) fn tokens(line: &str, marks: &[char]) -> Vec<Token> {
    let mut found = Vec::new();
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        if character.is_whitespace() {
            continue;
        }
        if marks.contains(&character) {
            break;
        }
        if matches!(character, '"' | '\'' | '`') {
            let mut text = String::new();
            let mut escaped = false;
            for inside in characters.by_ref() {
                if escaped {
                    text.push(inside);
                    escaped = false;
                } else if inside == '\\' {
                    escaped = true;
                } else if inside == character {
                    break;
                } else {
                    text.push(inside);
                }
            }
            found.push(Token::Text(text));
            continue;
        }
        if is_word(character) {
            let mut word = String::from(character);
            while characters.peek().copied().is_some_and(is_word) {
                word.extend(characters.next());
            }
            found.push(Token::Word(word));
            continue;
        }
        found.push(Token::Punct(character));
    }
    found
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | '$')
}

/// The marks that open a comment in a format weeder's scan has no dialect for.
fn marks(lang: Lang) -> &'static [char] {
    match lang {
        Lang::Other => &['#', ';'],
        _ => &[],
    }
}

/// Every setting a file written in brackets and braces states.
pub(crate) fn stated_as_tokens(file: &File<'_>, syntax: Syntax, slashed: bool) -> Vec<Stated> {
    let mut found: Vec<Stated> = Vec::new();
    let mut scope: Vec<String> = Vec::new();
    let mut declares = false;
    let mut open: Option<usize> = None;
    let mut depth: i32 = 0;
    for line in 1..=file.mask.line_count() {
        let code = file.mask.outside_comments(line);
        let code = if slashed {
            before_slashes(&code)
        } else {
            &code
        };
        let read = tokens(code, marks(file.lang));
        if syntax == Syntax::Table {
            if let Some((header, repeated)) = table_header(&read) {
                scope = header;
                declares = repeated;
                open = None;
                continue;
            }
        }
        let mut at = 0;
        while at < read.len() {
            if let Some(index) = open {
                match &read[at] {
                    Token::Text(text) => found[index].entries.push(Entry {
                        text: text.clone(),
                        line,
                    }),
                    Token::Word(word) if !is_number(word) => found[index].built = true,
                    Token::Word(_) => {}
                    Token::Punct(punct) => {
                        depth += nesting(*punct);
                        if depth <= 0 {
                            open = None;
                        }
                    }
                }
                at += 1;
                continue;
            }
            let named = match &read[at] {
                Token::Word(word) | Token::Text(word) => Some(word.clone()),
                Token::Punct('{') => {
                    scope.push(String::new());
                    None
                }
                Token::Punct('}') => {
                    scope.pop();
                    None
                }
                Token::Punct(_) => None,
            };
            let Some(key) =
                named.filter(|_| matches!(read.get(at + 1), Some(Token::Punct(':' | '='))))
            else {
                at += 1;
                continue;
            };
            at += 2;
            match read.get(at) {
                Some(Token::Punct('{')) => {
                    scope.push(key);
                    at += 1;
                }
                Some(Token::Punct('[')) => {
                    found.push(opened(key, &scope, line, declares));
                    open = Some(found.len() - 1);
                    depth = 1;
                    at += 1;
                }
                Some(Token::Text(text)) => {
                    let mut stated = opened(key, &scope, line, declares);
                    stated.entries.push(Entry {
                        text: text.clone(),
                        line,
                    });
                    found.push(stated);
                    at += 1;
                }
                Some(Token::Word(word)) => {
                    let mut stated = opened(key, &scope, line, declares);
                    stated.truth = truth(word);
                    stated.built = stated.truth.is_none() && !is_number(word);
                    stated.number = is_number(word).then(|| word.clone());
                    found.push(stated);
                    at += 1;
                }
                _ => {}
            }
        }
    }
    found
}

/// The header a line opens a table with, and whether the table is a repeated
/// one, which declares a target rather than stating settings for all of them.
fn table_header(read: &[Token]) -> Option<(Vec<String>, bool)> {
    if read.first() != Some(&Token::Punct('[')) {
        return None;
    }
    let repeated = read.get(1) == Some(&Token::Punct('['));
    let name = read.get(usize::from(repeated) + 1)?;
    match name {
        Token::Word(word) | Token::Text(word) => Some((vec![word.clone()], repeated)),
        Token::Punct(_) => None,
    }
}

fn nesting(punct: char) -> i32 {
    match punct {
        '[' | '{' => 1,
        ']' | '}' => -1,
        _ => 0,
    }
}

/// A line of JSON up to a `//` written outside a string, which is where a
/// comment opens in the JSON a compiler's settings are written in.
fn before_slashes(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    let mut previous = ' ';
    for (at, character) in line.char_indices() {
        if quoted {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                quoted = false;
            }
        } else if character == '"' {
            quoted = true;
        } else if character == '/' && previous == '/' {
            return &line[..at - 1];
        }
        previous = character;
    }
    line
}
