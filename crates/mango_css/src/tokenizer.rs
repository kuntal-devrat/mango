//! CSS3 lexical scanner backed by Servo's `cssparser` crate (CSS Syntax Level 3).
//!
//! Converts raw CSS text into Mango's [`Token`] stream using `cssparser::Parser`
//! so escaping, comments, strings, scientific notation, bad-string recovery, and
//! unquoted URLs follow the W3C CSS Syntax Module Level 3 specification.

use cssparser::{ParseError, Parser, Token as CpToken};

const MAX_NESTED_BLOCK_DEPTH: usize = 128;

/// Tokens produced by the CSS tokenizer.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// An identifier name (e.g. `color`, `div`, `sans-serif`).
    Ident(String),
    /// An at-keyword (e.g. `@media`, `@import`).
    AtKeyword(String),
    /// A hash token (e.g. `#header`, `#ff0033`).
    Hash(String),
    /// A quoted string literal (`"hello"` or `'world'`).
    String(String),
    /// A bad string literal (e.g. unescaped newline).
    BadString,
    /// A numeric value without a unit (e.g. `1.5`, `400`).
    Number(f32),
    /// A percentage value (e.g. `50%`).
    Percentage(f32),
    /// A numeric dimension with a unit (e.g. `16px`, `1.5em`, `2rem`, `100vh`).
    Dimension { value: f32, unit: String },
    /// Whitespace (spaces, tabs, newlines).
    Whitespace,
    /// Colon `:`
    Colon,
    /// Semicolon `;`
    Semicolon,
    /// Comma `,`
    Comma,
    /// Open bracket `[`
    OpenBracket,
    /// Close bracket `]`
    CloseBracket,
    /// Open parenthesis `(`
    OpenParen,
    /// Close parenthesis `)`
    CloseParen,
    /// Open curly brace `{`
    OpenCurly,
    /// Close curly brace `}`
    CloseCurly,
    /// Single delimiter character (e.g. `.`, `>`, `+`, `~`, `*`, `!`, `=`).
    Delim(char),
    /// Comment block `/* ... */`
    Comment(String),
    /// CDO token `<!--`
    Cdo,
    /// CDC token `-->`
    Cdc,
    /// End of input stream.
    Eof,
}

/// Tokenizer for CSS text backed by `cssparser`.
pub struct CssTokenizer;

impl CssTokenizer {
    /// Tokenizes an entire CSS string into a vector of [`Token`]s ending with [`Token::Eof`].
    pub fn tokenize(input: &str) -> Vec<Token> {
        let input = input.strip_prefix('\u{feff}').unwrap_or(input);
        let input = if let Some(s) = input.trim_start().strip_prefix("<![CDATA[") {
            s.trim_end().strip_suffix("]]>").unwrap_or(s)
        } else {
            input
        };
        let mut parser = Parser::new(input);
        let mut tokens = Vec::with_capacity((input.len() / 6).max(8));
        drain_tokens(&mut parser, &mut tokens, 0);
        tokens.push(Token::Eof);
        tokens
    }
}

fn drain_tokens<'i>(parser: &mut Parser<'i>, out: &mut Vec<Token>, depth: usize) {
    while let Ok(tok) = parser.next_including_whitespace_and_comments() {
        match tok {
            CpToken::Ident(s) => out.push(Token::Ident(s.to_string())),
            CpToken::AtKeyword(s) => out.push(Token::AtKeyword(s.to_string())),
            CpToken::Hash(s) | CpToken::IDHash(s) => out.push(Token::Hash(s.to_string())),
            CpToken::QuotedString(s) => out.push(Token::String(s.to_string())),
            CpToken::BadString(_) => out.push(Token::BadString),
            CpToken::UnquotedUrl(s) => {
                out.push(Token::Ident("url".to_string()));
                out.push(Token::OpenParen);
                out.push(Token::String(s.to_string()));
                out.push(Token::CloseParen);
            }
            CpToken::BadUrl(_) => {
                out.push(Token::Ident("url".to_string()));
                out.push(Token::OpenParen);
                out.push(Token::BadString);
                out.push(Token::CloseParen);
            }
            CpToken::Number { value, .. } => out.push(Token::Number(*value)),
            CpToken::Percentage { unit_value, .. } => {
                out.push(Token::Percentage(*unit_value * 100.0))
            }
            CpToken::Dimension { value, unit, .. } => out.push(Token::Dimension {
                value: *value,
                unit: unit.to_string(),
            }),
            CpToken::WhiteSpace(_) => out.push(Token::Whitespace),
            CpToken::Comment(c) => {
                let inner = c.strip_prefix("/*").unwrap_or(c);
                let inner = inner.strip_suffix("*/").unwrap_or(inner);
                out.push(Token::Comment(inner.to_string()));
            }
            CpToken::Colon => out.push(Token::Colon),
            CpToken::Semicolon => out.push(Token::Semicolon),
            CpToken::Comma => out.push(Token::Comma),
            CpToken::IncludeMatch => {
                out.push(Token::Delim('~'));
                out.push(Token::Delim('='));
            }
            CpToken::DashMatch => {
                out.push(Token::Delim('|'));
                out.push(Token::Delim('='));
            }
            CpToken::PrefixMatch => {
                out.push(Token::Delim('^'));
                out.push(Token::Delim('='));
            }
            CpToken::SuffixMatch => {
                out.push(Token::Delim('$'));
                out.push(Token::Delim('='));
            }
            CpToken::SubstringMatch => {
                out.push(Token::Delim('*'));
                out.push(Token::Delim('='));
            }
            CpToken::CDO => out.push(Token::Cdo),
            CpToken::CDC => out.push(Token::Cdc),
            CpToken::Delim(c) => out.push(Token::Delim(*c)),
            CpToken::Function(name) => {
                out.push(Token::Ident(name.to_string()));
                out.push(Token::OpenParen);
                if depth < MAX_NESTED_BLOCK_DEPTH {
                    let _ = parser.parse_nested_block(|nested| -> Result<(), ParseError<()>> {
                        drain_tokens(nested, out, depth + 1);
                        Ok(())
                    });
                }
                out.push(Token::CloseParen);
            }
            CpToken::ParenthesisBlock => {
                out.push(Token::OpenParen);
                if depth < MAX_NESTED_BLOCK_DEPTH {
                    let _ = parser.parse_nested_block(|nested| -> Result<(), ParseError<()>> {
                        drain_tokens(nested, out, depth + 1);
                        Ok(())
                    });
                }
                out.push(Token::CloseParen);
            }
            CpToken::SquareBracketBlock => {
                out.push(Token::OpenBracket);
                if depth < MAX_NESTED_BLOCK_DEPTH {
                    let _ = parser.parse_nested_block(|nested| -> Result<(), ParseError<()>> {
                        drain_tokens(nested, out, depth + 1);
                        Ok(())
                    });
                }
                out.push(Token::CloseBracket);
            }
            CpToken::CurlyBracketBlock => {
                out.push(Token::OpenCurly);
                if depth < MAX_NESTED_BLOCK_DEPTH {
                    let _ = parser.parse_nested_block(|nested| -> Result<(), ParseError<()>> {
                        drain_tokens(nested, out, depth + 1);
                        Ok(())
                    });
                }
                out.push(Token::CloseCurly);
            }
            CpToken::CloseParenthesis => out.push(Token::CloseParen),
            CpToken::CloseSquareBracket => out.push(Token::CloseBracket),
            CpToken::CloseCurlyBracket => out.push(Token::CloseCurly),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_ruleset() {
        let css = r#"h1.title { color: #ffa136; margin: 10px; font-size: 2rem; }"#;
        let tokens = CssTokenizer::tokenize(css);

        assert!(tokens.contains(&Token::Ident("h1".to_string())));
        assert!(tokens.contains(&Token::Delim('.')));
        assert!(tokens.contains(&Token::Ident("title".to_string())));
        assert!(tokens.contains(&Token::OpenCurly));
        assert!(tokens.contains(&Token::Ident("color".to_string())));
        assert!(tokens.contains(&Token::Colon));
        assert!(tokens.contains(&Token::Hash("ffa136".to_string())));
        assert!(tokens.contains(&Token::Dimension {
            value: 10.0,
            unit: "px".to_string()
        }));
        assert!(tokens.contains(&Token::Dimension {
            value: 2.0,
            unit: "rem".to_string()
        }));
        assert!(tokens.contains(&Token::CloseCurly));
    }

    #[test]
    fn test_tokenize_strings_and_comments() {
        let css = r#"/* Comment */ font-family: "Helvetica Neue", 'Arial';"#;
        let tokens = CssTokenizer::tokenize(css);

        assert_eq!(tokens[0], Token::Comment(" Comment ".to_string()));
        assert!(tokens.contains(&Token::String("Helvetica Neue".to_string())));
        assert!(tokens.contains(&Token::String("Arial".to_string())));
    }

    #[test]
    fn test_tokenize_hex_escapes() {
        let css = r#"content: "\a0· "; font-family: \48 elvetica;"#;
        let tokens = CssTokenizer::tokenize(css);
        assert!(tokens.contains(&Token::String("\u{00A0}· ".to_string())));
        assert!(tokens.contains(&Token::Ident("Helvetica".to_string())));
    }

    #[test]
    fn test_tokenize_signed_numbers_and_non_ascii() {
        let css = r#"margin: -.5px; padding: +.5em; opacity: .8; top: -10px;"#;
        let tokens = CssTokenizer::tokenize(css);
        assert!(tokens.contains(&Token::Dimension {
            value: -0.5,
            unit: "px".to_string()
        }));
        assert!(tokens.contains(&Token::Dimension {
            value: 0.5,
            unit: "em".to_string()
        }));
        assert!(tokens.contains(&Token::Number(0.8)));
        assert!(tokens.contains(&Token::Dimension {
            value: -10.0,
            unit: "px".to_string()
        }));

        // Non-ASCII idents (B5)
        let non_ascii_css = r#".café { color: red; }"#;
        let tokens2 = CssTokenizer::tokenize(non_ascii_css);
        assert!(tokens2.contains(&Token::Ident("café".to_string())));
    }

    #[test]
    fn test_tokenize_bad_string() {
        let css = "content: \"hello\nworld\";";
        let tokens = CssTokenizer::tokenize(css);
        assert!(tokens.contains(&Token::BadString));
    }

    #[test]
    fn test_tokenize_scientific_notation() {
        let css = "opacity: 1e3; margin: 2.5e-2px;";
        let tokens = CssTokenizer::tokenize(css);
        assert!(tokens.contains(&Token::Number(1000.0)));
        assert!(tokens.contains(&Token::Dimension {
            value: 0.025,
            unit: "px".to_string(),
        }));
    }

    #[test]
    fn test_tokenize_unquoted_url_with_numbers_and_dots() {
        let css = "src: url(/_next/static/media/AnthropicMono_Roman_Web-s.p.050e7498.woff2);";
        let tokens = CssTokenizer::tokenize(css);
        assert!(tokens.contains(&Token::Ident("url".to_string())));
        assert!(tokens.contains(&Token::OpenParen));
        assert!(tokens.contains(&Token::String(
            "/_next/static/media/AnthropicMono_Roman_Web-s.p.050e7498.woff2".to_string()
        )));
        assert!(tokens.contains(&Token::CloseParen));
    }
}
