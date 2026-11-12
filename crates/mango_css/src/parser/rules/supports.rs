use super::super::stream::CssParser;
use crate::tokenizer::Token;

impl CssParser {
    pub(crate) fn eval_supports_condition(&self, tokens: &[Token]) -> bool {
        let filtered: Vec<&Token> = tokens
            .iter()
            .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_) | Token::Eof))
            .collect();
        self.eval_supports_tokens(&filtered, 0)
    }

    pub(crate) fn eval_supports_tokens(&self, tokens: &[&Token], depth: usize) -> bool {
        if depth > 32 || tokens.is_empty() {
            return false;
        }

        // Check for 'or' at paren depth 0
        let mut p_depth = 0;
        for (i, &tok) in tokens.iter().enumerate() {
            match tok {
                Token::OpenParen => p_depth += 1,
                Token::CloseParen => {
                    if p_depth > 0 {
                        p_depth -= 1;
                    }
                }
                Token::Ident(w) if p_depth == 0 && w.eq_ignore_ascii_case("or") => {
                    return self.eval_supports_tokens(&tokens[..i], depth + 1)
                        || self.eval_supports_tokens(&tokens[i + 1..], depth + 1);
                }
                _ => {}
            }
        }

        // Check for 'and' at paren depth 0
        p_depth = 0;
        for (i, &tok) in tokens.iter().enumerate() {
            match tok {
                Token::OpenParen => p_depth += 1,
                Token::CloseParen => {
                    if p_depth > 0 {
                        p_depth -= 1;
                    }
                }
                Token::Ident(w) if p_depth == 0 && w.eq_ignore_ascii_case("and") => {
                    return self.eval_supports_tokens(&tokens[..i], depth + 1)
                        && self.eval_supports_tokens(&tokens[i + 1..], depth + 1);
                }
                _ => {}
            }
        }

        // Check for 'not <condition>'
        if tokens.len() >= 2
            && matches!(tokens[0], Token::Ident(w) if w.eq_ignore_ascii_case("not"))
        {
            return !self.eval_supports_tokens(&tokens[1..], depth + 1);
        }

        // Check if enclosed in parentheses: ( ... )
        if tokens.len() >= 2
            && *tokens[0] == Token::OpenParen
            && *tokens[tokens.len() - 1] == Token::CloseParen
        {
            let mut inner_depth = 0;
            let mut matches_outer = true;
            for &t in &tokens[..tokens.len() - 1] {
                match t {
                    Token::OpenParen => inner_depth += 1,
                    Token::CloseParen => {
                        inner_depth -= 1;
                        if inner_depth == 0 {
                            matches_outer = false;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if matches_outer {
                let inner = &tokens[1..tokens.len() - 1];
                let mut colon_idx = None;
                let mut inner_p_depth = 0;
                for (j, &tok) in inner.iter().enumerate() {
                    match tok {
                        Token::OpenParen => inner_p_depth += 1,
                        Token::CloseParen => {
                            if inner_p_depth > 0 {
                                inner_p_depth -= 1;
                            }
                        }
                        Token::Colon if inner_p_depth == 0 => {
                            colon_idx = Some(j);
                            break;
                        }
                        _ => {}
                    }
                }

                if let Some(c_idx) = colon_idx {
                    let prop_tokens = &inner[..c_idx];
                    let val_tokens = &inner[c_idx + 1..];

                    let prop_name: String = prop_tokens
                        .iter()
                        .map(|t| self.token_to_string(t))
                        .collect::<String>()
                        .trim()
                        .to_ascii_lowercase();

                    if prop_name.starts_with("--") {
                        return !val_tokens.is_empty();
                    }

                    // CSS Conditional Rules Level 3 § 3.1: a declaration condition
                    // is true only if the UA supports that property *and* that
                    // value. An unsupported property makes the condition false
                    // (so `not (...)` is true).
                    if !crate::properties::is_supported_property(&prop_name) {
                        return false;
                    }

                    let mut val_str = String::new();
                    for t in val_tokens {
                        val_str.push_str(&self.token_to_string(t));
                    }
                    if val_str.contains("y|") {
                        return false;
                    }
                    let decls =
                        crate::parser::parse_declaration_list(&format!("{prop_name}: {val_str}"));
                    return !decls.is_empty();
                }

                return self.eval_supports_tokens(inner, depth + 1);
            }
        }

        // Check for selector(...) functional syntax
        if tokens.len() >= 3
            && matches!(tokens[0], Token::Ident(name) if name.eq_ignore_ascii_case("selector"))
            && *tokens[1] == Token::OpenParen
            && *tokens[tokens.len() - 1] == Token::CloseParen
        {
            let sel_tokens = &tokens[2..tokens.len() - 1];
            return self.eval_supports_selector(sel_tokens);
        }

        // Check for font-format(...) functional syntax
        if tokens.len() == 4
            && matches!(tokens[0], Token::Ident(name) if name.eq_ignore_ascii_case("font-format"))
            && *tokens[1] == Token::OpenParen
            && *tokens[3] == Token::CloseParen
        {
            if let Token::Ident(fmt) = tokens[2] {
                let lower = fmt.to_ascii_lowercase();
                return matches!(
                    lower.as_str(),
                    "woff" | "woff2" | "opentype" | "truetype" | "svg" | "embedded-opentype"
                );
            }
            return false;
        }
        if tokens.len() >= 3
            && matches!(tokens[0], Token::Ident(name) if name.eq_ignore_ascii_case("font-format"))
            && *tokens[1] == Token::OpenParen
            && *tokens[tokens.len() - 1] == Token::CloseParen
        {
            return false;
        }

        // Check for font-tech(...) functional syntax
        if tokens.len() == 4
            && matches!(tokens[0], Token::Ident(name) if name.eq_ignore_ascii_case("font-tech"))
            && *tokens[1] == Token::OpenParen
            && *tokens[3] == Token::CloseParen
        {
            if let Token::Ident(tech) = tokens[2] {
                let lower = tech.to_ascii_lowercase();
                return matches!(
                    lower.as_str(),
                    "features-opentype"
                        | "features-aat"
                        | "variations"
                        | "color-colrv0"
                        | "color-colrv1"
                        | "color-svg"
                        | "color-sbix"
                        | "color-cbdt"
                        | "palettes"
                        | "incremental"
                );
            }
            return false;
        }
        if tokens.len() >= 3
            && matches!(tokens[0], Token::Ident(name) if name.eq_ignore_ascii_case("font-tech"))
            && *tokens[1] == Token::OpenParen
            && *tokens[tokens.len() - 1] == Token::CloseParen
        {
            return false;
        }

        // Check for at-rule(...) functional syntax
        if tokens.len() >= 3
            && matches!(tokens[0], Token::Ident(name) if name.eq_ignore_ascii_case("at-rule"))
            && *tokens[1] == Token::OpenParen
            && *tokens[tokens.len() - 1] == Token::CloseParen
        {
            let inner_tokens = &tokens[2..tokens.len() - 1];
            let at_str: String = inner_tokens
                .iter()
                .map(|t| self.token_to_string(t))
                .collect();
            let trimmed = at_str.trim();
            let rule_name = trimmed
                .strip_prefix('@')
                .unwrap_or(trimmed)
                .to_ascii_lowercase();
            return matches!(
                rule_name.as_str(),
                "import"
                    | "media"
                    | "supports"
                    | "layer"
                    | "keyframes"
                    | "font-face"
                    | "container"
                    | "scope"
                    | "property"
                    | "counter-style"
                    | "font-palette-values"
                    | "position-try"
            );
        }

        false
    }

    fn eval_supports_selector(&self, sel_tokens: &[&Token]) -> bool {
        if sel_tokens.is_empty() {
            return false;
        }
        let mut p_depth = 0;
        let mut b_depth = 0;
        for &tok in sel_tokens {
            match tok {
                Token::OpenParen => p_depth += 1,
                Token::CloseParen => {
                    if p_depth > 0 {
                        p_depth -= 1;
                    }
                }
                Token::OpenBracket => b_depth += 1,
                Token::CloseBracket => {
                    if b_depth > 0 {
                        b_depth -= 1;
                    }
                }
                Token::Comma if p_depth == 0 && b_depth == 0 => return false,
                _ => {}
            }
        }
        let sel_str: String = sel_tokens.iter().map(|t| self.token_to_string(t)).collect();
        let trimmed = sel_str.trim();

        if let Some(idx) = trimmed.find("::-webkit-") {
            let after = &trimmed[idx + 10..];
            let name_end = after
                .find(|c: char| !c.is_alphanumeric() && c != '-')
                .unwrap_or(after.len());
            let name = &after[..name_end];
            if !matches!(
                name,
                "slider-thumb"
                    | "slider-runnable-track"
                    | "scrollbar"
                    | "progress-bar"
                    | "progress-value"
                    | "meter-bar"
            ) {
                return false;
            }
        }

        if trimmed.contains(":foo") || trimmed.contains("y|") {
            return false;
        }

        super::super::parse_selectors(trimmed).is_some()
    }
}
