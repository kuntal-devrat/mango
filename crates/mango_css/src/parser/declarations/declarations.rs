use crate::parser::declarations::animation::{
    is_transition_animation_property, parse_transition_animation_property,
    try_parse_container_name, try_parse_container_shorthand, try_parse_container_type,
    try_parse_will_change,
};
use crate::parser::declarations::functions::try_parse_aspect_ratio;
use crate::parser::declarations::transforms::try_parse_transform_list;
use crate::parser::declarations::typography::{
    try_parse_content, try_parse_counter_actions, try_parse_font_feature_settings,
    try_parse_font_variation_settings, try_parse_hyphens, try_parse_line_clamp,
    try_parse_overflow_wrap, try_parse_quotes, try_parse_text_decoration,
    try_parse_text_decoration_color, try_parse_text_decoration_line,
    try_parse_text_decoration_style, try_parse_text_decoration_thickness,
    try_parse_text_emphasis_style, try_parse_text_underline_offset, try_parse_white_space,
    try_parse_word_break,
};
use crate::parser::declarations::value::{parse_value_from_tokens, try_parse_cursor};
use crate::parser::declarations::visual::{
    split_commas, try_parse_background_attachment, try_parse_background_blend_mode,
    try_parse_background_clip, try_parse_background_origin, try_parse_blend_mode,
    try_parse_border_image, try_parse_border_shape, try_parse_clip, try_parse_clip_path,
    try_parse_corner_shape, try_parse_filter_list, try_parse_isolation,
    try_parse_layered_background_images, try_parse_mask_composite, try_parse_mask_mode,
    try_parse_text_shadow,
};
use crate::parser::stream::CssParser;
use crate::properties::Declaration;
use crate::tokenizer::Token;
use crate::values::{
    CaptionSide, Clear, Display, FlexWrap, Float, Overflow, TableLayout, Value, Visibility,
};

impl CssParser {
    pub(crate) fn parse_single_property_declaration(
        &self,
        prop_name: String,
        value_tokens: Vec<Token>,
        important: bool,
        declarations: &mut Vec<Declaration>,
    ) {
        let prop_lower: std::borrow::Cow<'_, str> =
            if prop_name.bytes().any(|b| b.is_ascii_uppercase()) {
                std::borrow::Cow::Owned(prop_name.to_ascii_lowercase())
            } else {
                std::borrow::Cow::Borrowed(prop_name.as_str())
            };
        if prop_lower == "font" {
            let expanded_font = super::font::parse_font_shorthand(&value_tokens, important);
            if !expanded_font.is_empty() {
                declarations.extend(expanded_font);
                return;
            }
        }

        // transition-* / animation-* properties are parsed into longhand declaration lists.
        if is_transition_animation_property(&prop_lower) {
            let decls = parse_transition_animation_property(&prop_lower, &value_tokens, important);
            declarations.extend(decls);
            return;
        }

        if prop_lower == "background" {
            let groups = split_commas(&value_tokens);
            if groups.len() > 1 {
                let mut all_vals = Vec::new();
                for (idx, g) in groups.iter().enumerate() {
                    if idx > 0 {
                        all_vals.push(Value::Keyword(",".to_string()));
                    }
                    if let Some(val) = parse_value_from_tokens(g) {
                        match val {
                            Value::List(inner) => all_vals.extend(inner),
                            single => all_vals.push(single),
                        }
                    }
                }
                if !all_vals.is_empty() {
                    let decl = Declaration::new(prop_name, Value::List(all_vals), important);
                    for expanded in decl.expand_shorthand() {
                        declarations.push(expanded);
                    }
                    return;
                }
            }
        }

        let non_ws_val: smallvec::SmallVec<[&Token; 8]> = value_tokens
            .iter()
            .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
            .collect();
        let parsed_val = if non_ws_val.len() == 1
            && let Token::Ident(ident) = non_ws_val[0]
            && (ident.eq_ignore_ascii_case("initial")
                || ident.eq_ignore_ascii_case("inherit")
                || ident.eq_ignore_ascii_case("unset")
                || ident.eq_ignore_ascii_case("revert")
                || ident.eq_ignore_ascii_case("revert-layer")
                || ident.eq_ignore_ascii_case("revert-rule"))
        {
            Some(Value::Keyword(ident.to_ascii_lowercase()))
        } else {
            match prop_lower.as_ref() {
                "text-wrap" => match value_tokens.iter().find_map(|t| match t {
                    Token::Ident(s) => Some(s.to_ascii_lowercase()),
                    _ => None,
                }) {
                    Some(s) if crate::values::TextWrap::parse(&s).is_some() => {
                        Some(Value::Keyword(s))
                    }
                    _ => parse_value_from_tokens(&value_tokens),
                },
                "frame-sizing" => {
                    if non_ws_val.len() == 1
                        && let Token::Ident(s) = non_ws_val[0]
                    {
                        crate::values::FrameSizing::parse(s).map(Value::FrameSizing)
                    } else if non_ws_val.len() > 2
                        && let Token::Ident(name) = non_ws_val[0]
                        && name.eq_ignore_ascii_case("var")
                        && matches!(non_ws_val[1], Token::OpenParen)
                    {
                        parse_value_from_tokens(&value_tokens)
                    } else {
                        None
                    }
                }
                "aspect-ratio" => try_parse_aspect_ratio(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "flex-wrap" => try_parse_flex_wrap(&value_tokens),
                "flex-line-count" => try_parse_flex_line_count(&value_tokens),
                "transform" | "-webkit-transform" | "-moz-transform" | "-ms-transform"
                | "-o-transform" => try_parse_transform_list(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "text-shadow" => try_parse_text_shadow(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "word-break" => try_parse_word_break(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "overflow-wrap" | "word-wrap" => try_parse_overflow_wrap(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "hyphens" => try_parse_hyphens(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "line-clamp" | "-webkit-line-clamp" => try_parse_line_clamp(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "font-variation-settings" => try_parse_font_variation_settings(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "font-feature-settings" => try_parse_font_feature_settings(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "text-emphasis-style" => try_parse_text_emphasis_style(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "text-decoration-line" => try_parse_text_decoration_line(&value_tokens),
                "text-decoration-style" => try_parse_text_decoration_style(&value_tokens),
                "text-decoration-color" => try_parse_text_decoration_color(&value_tokens),
                "text-decoration-thickness" => try_parse_text_decoration_thickness(&value_tokens),
                "text-underline-offset" => try_parse_text_underline_offset(&value_tokens),
                "text-decoration" => try_parse_text_decoration(&value_tokens),
                "filter" | "-webkit-filter" | "backdrop-filter" | "-webkit-backdrop-filter" => {
                    try_parse_filter_list(&value_tokens)
                        .or_else(|| parse_value_from_tokens(&value_tokens))
                }
                "clip" => {
                    try_parse_clip(&value_tokens).or_else(|| parse_value_from_tokens(&value_tokens))
                }
                "clip-path" | "-webkit-clip-path" => try_parse_clip_path(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "corner-shape"
                | "corner-top-left-shape"
                | "corner-top-right-shape"
                | "corner-bottom-right-shape"
                | "corner-bottom-left-shape" => try_parse_corner_shape(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "border-shape" => try_parse_border_shape(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "mix-blend-mode" => try_parse_blend_mode(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "background-blend-mode" => try_parse_background_blend_mode(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "background-attachment" => try_parse_background_attachment(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "background-clip" | "-webkit-background-clip" => {
                    try_parse_background_clip(&value_tokens)
                        .or_else(|| parse_value_from_tokens(&value_tokens))
                }
                "background-origin" | "-webkit-background-origin" => {
                    try_parse_background_origin(&value_tokens)
                        .or_else(|| parse_value_from_tokens(&value_tokens))
                }
                "border-image" | "border-image-source" => try_parse_border_image(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "mask-composite" | "-webkit-mask-composite" => {
                    try_parse_mask_composite(&value_tokens)
                        .or_else(|| parse_value_from_tokens(&value_tokens))
                }
                "isolation" => try_parse_isolation(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "background-image" => try_parse_layered_background_images(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "mask-mode" | "-webkit-mask-mode" => try_parse_mask_mode(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "will-change" => try_parse_will_change(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "white-space" => try_parse_white_space(&value_tokens),
                "cursor" => try_parse_cursor(&value_tokens),
                "box-shadow" => self
                    .parse_box_shadow(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "grid-template-columns"
                | "grid-template-rows"
                | "grid-auto-columns"
                | "grid-auto-rows" => self
                    .parse_grid_track_list(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "grid-template" | "grid" => self
                    .parse_grid_template_shorthand(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "grid-template-areas" => self
                    .parse_grid_template_areas(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "grid-column" | "grid-row" | "grid-area" | "grid-column-start"
                | "grid-column-end" | "grid-row-start" | "grid-row-end" => self
                    .parse_grid_placement_or_shorthand(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "grid-auto-flow" => self
                    .parse_grid_auto_flow(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "content" => try_parse_content(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "counter-reset" => try_parse_counter_actions(&value_tokens, 0)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "counter-increment" => try_parse_counter_actions(&value_tokens, 1)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "quotes" => try_parse_quotes(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "container-type" => try_parse_container_type(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "container-name" => try_parse_container_name(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "container" => try_parse_container_shorthand(&value_tokens)
                    .or_else(|| parse_value_from_tokens(&value_tokens)),
                "table-layout" => {
                    let first_ident = value_tokens.iter().find_map(|t| match t {
                        Token::Ident(s) => Some(s.to_ascii_lowercase()),
                        _ => None,
                    });
                    match first_ident.as_deref() {
                        Some("fixed") => Some(Value::TableLayout(TableLayout::Fixed)),
                        Some("auto") => Some(Value::TableLayout(TableLayout::Auto)),
                        _ => parse_value_from_tokens(&value_tokens),
                    }
                }
                "caption-side" => {
                    let first_ident = value_tokens.iter().find_map(|t| match t {
                        Token::Ident(s) => Some(s.to_ascii_lowercase()),
                        _ => None,
                    });
                    match first_ident.as_deref() {
                        Some("top") => Some(Value::CaptionSide(CaptionSide::Top)),
                        Some("bottom") => Some(Value::CaptionSide(CaptionSide::Bottom)),
                        _ => parse_value_from_tokens(&value_tokens),
                    }
                }
                "display" => {
                    // `display` has a closed set of keywords. Parse it into a typed
                    // `Value::Display` so that validation and the cascade agree on
                    // the representation. Note that `none` is *not* handled by the
                    // generic keyword path in `parse_value_from_tokens`.
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    if non_ws.len() == 1 {
                        if let Token::Ident(s) = non_ws[0] {
                            let lower = s.to_ascii_lowercase();
                            let disp = match lower.as_str() {
                                "none" => Some(Display::None),
                                "block" => Some(Display::Block),
                                "inline" => Some(Display::Inline),
                                "inline-block" => Some(Display::InlineBlock),
                                "flex" => Some(Display::Flex),
                                "inline-flex" => Some(Display::InlineFlex),
                                "grid" => Some(Display::Grid),
                                "inline-grid" => Some(Display::InlineGrid),
                                "grid-lanes" => Some(Display::GridLanes),
                                "flow-root" => Some(Display::FlowRoot),
                                "contents" => Some(Display::Contents),
                                "table" => Some(Display::Table),
                                "inline-table" => Some(Display::InlineTable),
                                "table-row" => Some(Display::TableRow),
                                "table-cell" => Some(Display::TableCell),
                                "table-caption" => Some(Display::TableCaption),
                                "table-row-group" => Some(Display::TableRowGroup),
                                "table-header-group" => Some(Display::TableHeaderGroup),
                                "table-footer-group" => Some(Display::TableFooterGroup),
                                "table-column" => Some(Display::TableColumn),
                                "table-column-group" => Some(Display::TableColumnGroup),
                                "list-item" => Some(Display::ListItem),
                                "ruby" => Some(Display::Ruby),
                                "ruby-base" => Some(Display::RubyBase),
                                "ruby-text" => Some(Display::RubyText),
                                _ => None,
                            };
                            disp.map(Value::Display)
                        } else {
                            None
                        }
                    } else if non_ws.len() == 2
                        && let (Token::Ident(a), Token::Ident(b)) = (non_ws[0], non_ws[1])
                    {
                        let a = a.to_ascii_lowercase();
                        let b = b.to_ascii_lowercase();
                        let pair = (a.as_str(), b.as_str());
                        let disp = match pair {
                            ("inline", "grid") | ("grid", "inline") => Some(Display::InlineGrid),
                            ("block", "grid") | ("grid", "block") => Some(Display::Grid),
                            ("inline", "grid-lanes") | ("grid-lanes", "inline") => {
                                Some(Display::InlineGridLanes)
                            }
                            ("block", "grid-lanes") | ("grid-lanes", "block") => {
                                Some(Display::GridLanes)
                            }
                            ("inline", "flex") | ("flex", "inline") => Some(Display::InlineFlex),
                            ("block", "flex") | ("flex", "block") => Some(Display::Flex),
                            ("inline", "table") | ("table", "inline") => Some(Display::InlineTable),
                            ("block", "table") | ("table", "block") => Some(Display::Table),
                            ("inline", "flow-root") | ("flow-root", "inline") => {
                                Some(Display::InlineBlock)
                            }
                            ("block", "flow-root") | ("flow-root", "block") => {
                                Some(Display::FlowRoot)
                            }
                            ("inline", "flow") | ("flow", "inline") => Some(Display::Inline),
                            ("block", "flow") | ("flow", "block") => Some(Display::Block),
                            _ => None,
                        };
                        disp.map(Value::Display)
                    } else {
                        None
                    }
                }
                "clear" => {
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    if non_ws.len() == 1 {
                        if let Token::Ident(s) = non_ws[0] {
                            match s.to_ascii_lowercase().as_str() {
                                "none" => Some(Value::Clear(Clear::None)),
                                "left" => Some(Value::Clear(Clear::Left)),
                                "right" => Some(Value::Clear(Clear::Right)),
                                "both" => Some(Value::Clear(Clear::Both)),
                                "inline-start" => Some(Value::Clear(Clear::InlineStart)),
                                "inline-end" => Some(Value::Clear(Clear::InlineEnd)),
                                _ => parse_value_from_tokens(&value_tokens),
                            }
                        } else {
                            parse_value_from_tokens(&value_tokens)
                        }
                    } else {
                        None
                    }
                }
                "float" => {
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    if non_ws.len() == 1 {
                        if let Token::Ident(s) = non_ws[0] {
                            match s.to_ascii_lowercase().as_str() {
                                "none" => Some(Value::Float(Float::None)),
                                "left" => Some(Value::Float(Float::Left)),
                                "right" => Some(Value::Float(Float::Right)),
                                "inline-start" => Some(Value::Float(Float::InlineStart)),
                                "inline-end" => Some(Value::Float(Float::InlineEnd)),
                                _ => parse_value_from_tokens(&value_tokens),
                            }
                        } else {
                            parse_value_from_tokens(&value_tokens)
                        }
                    } else {
                        None
                    }
                }
                "resize" => {
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    if non_ws.len() == 1 {
                        if let Token::Ident(s) = non_ws[0] {
                            match s.to_ascii_lowercase().as_str() {
                                "none" | "both" | "horizontal" | "vertical" | "block"
                                | "inline" => Some(Value::Keyword(s.to_ascii_lowercase())),
                                _ => parse_value_from_tokens(&value_tokens),
                            }
                        } else {
                            parse_value_from_tokens(&value_tokens)
                        }
                    } else {
                        None
                    }
                }
                "visibility" => {
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    if non_ws.len() == 1 {
                        if let Token::Ident(s) = non_ws[0] {
                            match s.to_ascii_lowercase().as_str() {
                                "visible" => Some(Value::Visibility(Visibility::Visible)),
                                "hidden" => Some(Value::Visibility(Visibility::Hidden)),
                                "collapse" => Some(Value::Visibility(Visibility::Collapse)),
                                _ => parse_value_from_tokens(&value_tokens),
                            }
                        } else {
                            parse_value_from_tokens(&value_tokens)
                        }
                    } else {
                        None
                    }
                }
                "content-visibility" => {
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    if non_ws.len() == 1 {
                        if let Token::Ident(s) = non_ws[0] {
                            match s.to_ascii_lowercase().as_str() {
                                "visible" => Some(Value::Keyword("visible".to_string())),
                                "auto" => Some(Value::Keyword("auto".to_string())),
                                "hidden" => Some(Value::Keyword("hidden".to_string())),
                                "inherit" | "initial" | "unset" | "revert" | "revert-layer" => {
                                    parse_value_from_tokens(&value_tokens)
                                }
                                _ => None,
                            }
                        } else {
                            parse_value_from_tokens(&value_tokens)
                        }
                    } else {
                        None
                    }
                }
                "overflow" | "overflow-x" | "overflow-y" => {
                    let non_ws: Vec<&Token> = value_tokens
                        .iter()
                        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
                        .collect();
                    let to_ov = |tok: &Token| match tok {
                        Token::Ident(s) => match s.to_ascii_lowercase().as_str() {
                            "visible" => Some(Overflow::Visible),
                            "hidden" => Some(Overflow::Hidden),
                            "scroll" => Some(Overflow::Scroll),
                            "auto" => Some(Overflow::Auto),
                            "clip" => Some(Overflow::Clip),
                            _ => None,
                        },
                        _ => None,
                    };
                    if non_ws.len() == 1 {
                        to_ov(non_ws[0])
                            .map(Value::Overflow)
                            .or_else(|| parse_value_from_tokens(&value_tokens))
                    } else if non_ws.len() == 2 && prop_lower == "overflow" {
                        let ox = to_ov(non_ws[0]);
                        let oy = to_ov(non_ws[1]);
                        if let (Some(x), Some(y)) = (ox, oy) {
                            Some(Value::List(vec![Value::Overflow(x), Value::Overflow(y)]))
                        } else {
                            parse_value_from_tokens(&value_tokens)
                        }
                    } else {
                        None
                    }
                }
                "margin-trim" => {
                    let mut idents: Vec<String> = Vec::new();
                    let mut only_idents = true;
                    for token in &value_tokens {
                        match token {
                            Token::Whitespace | Token::Comment(_) => {}
                            Token::Ident(s) => idents.push(s.to_ascii_lowercase()),
                            _ => only_idents = false,
                        }
                    }
                    if !only_idents || idents.is_empty() {
                        None
                    } else if idents.len() == 1 && idents[0] == "none" {
                        Some(Value::Keyword("none".to_string()))
                    } else {
                        let mut has_block = false;
                        let mut has_block_start = false;
                        let mut has_block_end = false;
                        let mut has_inline = false;
                        let mut has_inline_start = false;
                        let mut has_inline_end = false;
                        let mut valid = true;

                        for id in &idents {
                            match id.as_str() {
                                "block" if !has_block && !has_block_start && !has_block_end => {
                                    has_block = true;
                                }
                                "inline" if !has_inline && !has_inline_start && !has_inline_end => {
                                    has_inline = true;
                                }
                                "block-start" if !has_block && !has_block_start => {
                                    has_block_start = true;
                                }
                                "block-end" if !has_block && !has_block_end => {
                                    has_block_end = true;
                                }
                                "inline-start" if !has_inline && !has_inline_start => {
                                    has_inline_start = true;
                                }
                                "inline-end" if !has_inline && !has_inline_end => {
                                    has_inline_end = true;
                                }
                                _ => {
                                    valid = false;
                                    break;
                                }
                            }
                        }

                        if !valid {
                            None
                        } else {
                            if has_block_start && has_block_end {
                                has_block = true;
                                has_block_start = false;
                                has_block_end = false;
                            }
                            if has_inline_start && has_inline_end {
                                has_inline = true;
                                has_inline_start = false;
                                has_inline_end = false;
                            }
                            let mut parts = Vec::new();
                            if has_block {
                                parts.push("block");
                            }
                            if has_block_start {
                                parts.push("block-start");
                            }
                            if has_block_end {
                                parts.push("block-end");
                            }
                            if has_inline {
                                parts.push("inline");
                            }
                            if has_inline_start {
                                parts.push("inline-start");
                            }
                            if has_inline_end {
                                parts.push("inline-end");
                            }

                            Some(Value::Keyword(parts.join(" ")))
                        }
                    }
                }
                "align-self" => super::grid_shadow::try_parse_align_self(&value_tokens),
                "justify-self" => super::grid_shadow::try_parse_justify_self(&value_tokens),
                "place-self" => super::grid_shadow::try_parse_place_self(&value_tokens),
                _ => {
                    if prop_name.starts_with("--") || prop_lower == "initial-value" {
                        if let Some((var_val, consumed)) =
                            crate::parser::declarations::functions::parse_var_call(&value_tokens)
                            && value_tokens[consumed..]
                                .iter()
                                .all(|t| matches!(t, Token::Whitespace | Token::Comment(_)))
                        {
                            Some(var_val)
                        } else {
                            let mut raw = String::new();
                            for tok in &value_tokens {
                                raw.push_str(&self.token_to_string(tok));
                            }
                            let trimmed = raw.trim().to_string();
                            if !trimmed.is_empty() {
                                if let Some(v_parsed) = parse_value_from_tokens(&value_tokens) {
                                    match v_parsed {
                                        Value::Color(_) => Some(Value::String(trimmed)),
                                        other => Some(other),
                                    }
                                } else {
                                    Some(Value::String(trimmed))
                                }
                            } else {
                                None
                            }
                        }
                    } else {
                        parse_value_from_tokens(&value_tokens)
                    }
                }
            }
        };

        if let Some(parsed_val) = parsed_val {
            if !crate::properties::validation::is_valid_property_value(&prop_lower, &parsed_val) {
                return;
            }
            let normalized_val =
                super::font::normalize_unitless_zero_lengths(&prop_lower, parsed_val);
            let decl = Declaration::new(prop_name, normalized_val, important);
            // Expand shorthands (e.g. margin, padding, border) immediately
            for expanded in decl.expand_shorthand() {
                declarations.push(expanded);
            }
        }
    }

    pub(crate) fn parse_font_shorthand(
        &self,
        tokens: &[Token],
        important: bool,
    ) -> Vec<Declaration> {
        super::font::parse_font_shorthand(tokens, important)
    }
}

fn try_parse_flex_wrap(tokens: &[Token]) -> Option<Value> {
    let filtered: Vec<&Token> = tokens
        .iter()
        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
        .collect();

    if filtered.is_empty() {
        return None;
    }

    if filtered.len() == 1 {
        if let Token::Ident(ident) = filtered[0] {
            return match ident.to_ascii_lowercase().as_str() {
                "nowrap" => Some(Value::FlexWrap(FlexWrap::NoWrap)),
                "wrap" => Some(Value::FlexWrap(FlexWrap::Wrap)),
                "wrap-reverse" => Some(Value::FlexWrap(FlexWrap::WrapReverse)),
                "balance" => Some(Value::FlexWrap(FlexWrap::Balance)),
                _ => None,
            };
        }
        return None;
    }

    if filtered.len() == 2 {
        if let (Token::Ident(a), Token::Ident(b)) = (filtered[0], filtered[1]) {
            let a_str = a.to_ascii_lowercase();
            let b_str = b.to_ascii_lowercase();
            return match (a_str.as_str(), b_str.as_str()) {
                ("wrap", "balance") | ("balance", "wrap") => {
                    Some(Value::FlexWrap(FlexWrap::Balance))
                }
                ("wrap-reverse", "balance") | ("balance", "wrap-reverse") => {
                    Some(Value::FlexWrap(FlexWrap::WrapReverseBalance))
                }
                _ => None,
            };
        }
    }

    None
}

fn try_parse_flex_line_count(tokens: &[Token]) -> Option<Value> {
    let filtered: Vec<&Token> = tokens
        .iter()
        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
        .collect();

    if filtered.is_empty() {
        return None;
    }

    if filtered.len() == 1 {
        if let Token::Number(value) = filtered[0] {
            if *value >= 1.0 && value.fract() == 0.0 {
                return Some(Value::Number(*value));
            }
            return None;
        }
    }

    // Support calc(), round(), etc.
    if let Some((calc_val, consumed)) = crate::parser::declarations::math::parse_math_call(tokens) {
        let remaining = &tokens[consumed..];
        if remaining
            .iter()
            .all(|t| matches!(t, Token::Whitespace | Token::Comment(_)))
        {
            return Some(calc_val);
        }
    }

    None
}
