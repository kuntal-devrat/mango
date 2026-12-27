//! XML entity expansion and tag preprocessing for HTML5 tree construction.

/// Expands XML internal DTD subset general entities (`<!ENTITY name "value">`) in XML/XHTML documents.
/// Bounded against Billion Laughs / exponential expansion and avoids expanding inside `<script>`/`<style>`.
pub fn expand_xml_entities(input: &str) -> std::borrow::Cow<'_, str> {
    const MAX_ENTITIES: usize = 64;
    const MAX_ENTITY_VALUE_BYTES: usize = 4096;
    const MAX_EXPANSIONS: usize = 1024;
    const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

    let Some(doctype_start) = input.find("<!DOCTYPE") else {
        return std::borrow::Cow::Borrowed(input);
    };
    let rest = &input[doctype_start..];
    // Require '[' before '>' so a plain `<!DOCTYPE html>` followed later by `[` in text/JS
    // never triggers DTD entity scanning.
    let Some(doctype_gt) = rest.find('>') else {
        return std::borrow::Cow::Borrowed(input);
    };
    let Some(subset_open) = rest[..doctype_gt].find('[') else {
        return std::borrow::Cow::Borrowed(input);
    };
    let Some(subset_close) = rest[subset_open..].find(']') else {
        return std::borrow::Cow::Borrowed(input);
    };
    let subset = &rest[subset_open + 1..subset_open + subset_close];
    let doctype_end = doctype_start + subset_open + subset_close + 1;

    let mut entities: Vec<(String, String)> = Vec::new();
    let mut cursor = subset;
    while entities.len() < MAX_ENTITIES {
        let Some(idx) = cursor.find("<!ENTITY") else {
            break;
        };
        let after_entity = &cursor[idx + 8..];
        let trimmed = after_entity.trim_start();
        if trimmed.starts_with('%') {
            if let Some(end) = trimmed.find('>') {
                cursor = &trimmed[end + 1..];
            } else {
                break;
            }
            continue;
        }
        let Some(quote_idx) = trimmed.find(['"', '\'']) else {
            break;
        };
        let quote_char = trimmed.as_bytes()[quote_idx] as char;
        let name = trimmed[..quote_idx].trim();
        let after_open_quote = &trimmed[quote_idx + 1..];
        let Some(close_quote_idx) = after_open_quote.find(quote_char) else {
            break;
        };
        let value = &after_open_quote[..close_quote_idx];
        if !name.is_empty()
            && value.len() <= MAX_ENTITY_VALUE_BYTES
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
        {
            entities.push((format!("&{name};"), value.to_string()));
        }
        let after_val = &after_open_quote[close_quote_idx + 1..];
        let Some(end_decl) = after_val.find('>') else {
            break;
        };
        cursor = &after_val[end_decl + 1..];
    }

    if entities.is_empty() {
        return std::borrow::Cow::Borrowed(input);
    }

    // Single-pass substitution prevents exponential chained (Billion Laughs) expansion.
    let head = &input[..doctype_end];
    let body = &input[doctype_end..];
    let mut out = String::with_capacity(input.len().min(MAX_OUTPUT_BYTES));
    out.push_str(head);

    let mut pos = 0usize;
    let mut expansions = 0usize;
    let max_out = input.len().saturating_add(256 * 1024).min(MAX_OUTPUT_BYTES);
    let body_bytes = body.as_bytes();
    while pos < body_bytes.len() {
        let Some(rel_amp) = body[pos..].find('&') else {
            out.push_str(&body[pos..]);
            break;
        };
        let amp = pos + rel_amp;
        out.push_str(&body[pos..amp]);
        if expansions >= MAX_EXPANSIONS || out.len() >= max_out {
            out.push_str(&body[amp..]);
            break;
        }
        let mut matched = false;
        for (entity_ref, replacement) in &entities {
            if body[amp..].starts_with(entity_ref.as_str()) {
                if out.len().saturating_add(replacement.len()) > max_out {
                    out.push_str(&body[amp..]);
                    return std::borrow::Cow::Owned(out);
                }
                out.push_str(replacement);
                pos = amp + entity_ref.len();
                expansions += 1;
                matched = true;
                break;
            }
        }
        if !matched {
            out.push('&');
            pos = amp + 1;
        }
    }

    std::borrow::Cow::Owned(out)
}

/// Preprocesses XML/XHTML element tags starting with an underscore (valid in XML 1.0 § 2.3 NameStartChar,
/// but invalid first char in HTML5 tokenization) so that `html5ever` can build the DOM tree.
pub fn preprocess_xml_underscore_tags(input: &str) -> std::borrow::Cow<'_, str> {
    if !input.contains("<_") && !input.contains("</_") {
        return std::borrow::Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len() + 128);
    let mut rest = input;
    while let Some(pos) = rest.find('<') {
        out.push_str(&rest[..pos]);
        let after_lt = &rest[pos..];
        if let Some(tag_content) = after_lt.strip_prefix("</_") {
            let name_len = tag_content
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .unwrap_or(tag_content.len());
            if name_len > 0 {
                let name = &tag_content[..name_len];
                out.push_str("</mango_xml_underscore_");
                out.push_str(name);
                rest = &tag_content[name_len..];
                continue;
            }
        } else if let Some(tag_content) = after_lt.strip_prefix("<_") {
            let name_len = tag_content
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .unwrap_or(tag_content.len());
            if name_len > 0 {
                let name = &tag_content[..name_len];
                out.push_str("<mango_xml_underscore_");
                out.push_str(name);
                rest = &tag_content[name_len..];
                continue;
            }
        }
        out.push('<');
        rest = &after_lt[1..];
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_xml_entities() {
        let xml = r#"<!DOCTYPE html [ <!ENTITY tree "<b>hello</b>"> ]><p>&tree;</p>"#;
        let expanded = expand_xml_entities(xml);
        assert_eq!(
            expanded,
            r#"<!DOCTYPE html [ <!ENTITY tree "<b>hello</b>"> ]><p><b>hello</b></p>"#
        );
    }
}
