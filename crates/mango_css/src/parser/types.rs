use crate::properties::Declaration;
use crate::selectors::SelectorList;
use crate::values::{FontDisplay, FontStyle, FontWeight, Value};

/// A parsed CSS stylesheet containing style rules and at-rules.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
    pub scoping_element: Option<mango_html::dom::NodeId>,
    pub owner_parent: Option<mango_html::dom::NodeId>,
}

impl Stylesheet {
    pub fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules,
            scoping_element: None,
            owner_parent: None,
        }
    }

    /// Resolves inline imports (e.g. `data:` URLs or optional local directory files)
    /// into the stylesheet, honoring `supports(...)`, `layer(...)`, and media query conditions.
    pub fn resolve_imports(
        &mut self,
        base_dir: Option<&std::path::Path>,
        env: Option<&crate::MediaEnvironment>,
    ) {
        let default_env = crate::MediaEnvironment::default();
        let env_ref = env.unwrap_or(&default_env);
        let mut new_rules = Vec::new();
        for rule in self.rules.drain(..) {
            if let Rule::Import(import) = rule {
                if !import.supports_matches {
                    continue;
                }
                if let Some(ref media) = import.media {
                    if !crate::matches_media_query_env(media, 1280.0, 900.0, env_ref) {
                        continue;
                    }
                }
                let imported_css = if import.url.trim().starts_with("data:") {
                    decode_data_url(&import.url)
                } else if let Some(dir) = base_dir {
                    let path = dir.join(&import.url);
                    std::fs::read_to_string(&path).ok()
                } else {
                    None
                };

                if let Some(css) = imported_css {
                    let mut imported_sheet = crate::parser::parse_stylesheet(&css);
                    imported_sheet.resolve_imports(base_dir, Some(env_ref));
                    let mut content_rules = imported_sheet.rules;
                    if let Some(mut sc) = import.scope {
                        sc.rules = content_rules;
                        content_rules = vec![Rule::Scope(sc)];
                    }
                    if let Some(ref lname) = import.layer {
                        new_rules.push(Rule::Layer(LayerRule {
                            name: if lname.is_empty() {
                                None
                            } else {
                                Some(lname.clone())
                            },
                            rules: content_rules,
                        }));
                    } else {
                        new_rules.extend(content_rules);
                    }
                } else {
                    if let Some(ref lname) = import.layer {
                        new_rules.push(Rule::Layer(LayerRule {
                            name: if lname.is_empty() {
                                None
                            } else {
                                Some(lname.clone())
                            },
                            rules: Vec::new(),
                        }));
                    }
                    new_rules.push(Rule::Import(import));
                }
            } else {
                new_rules.push(rule);
            }
        }
        self.rules = new_rules;
    }
}

fn decode_data_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let data = trimmed.strip_prefix("data:")?;
    let comma_pos = data.find(',')?;
    let metadata = &data[..comma_pos];
    let payload = &data[comma_pos + 1..];
    let is_base64 = metadata
        .split(';')
        .any(|p| p.trim().eq_ignore_ascii_case("base64"));
    if is_base64 {
        let clean: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        decode_base64_string(&clean)
    } else {
        Some(decode_percent_string(payload))
    }
}

fn decode_percent_string(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = bytes[i + 1];
            let h2 = bytes[i + 2];
            let v1 = match h1 {
                b'0'..=b'9' => Some(h1 - b'0'),
                b'a'..=b'f' => Some(h1 - b'a' + 10),
                b'A'..=b'F' => Some(h1 - b'A' + 10),
                _ => None,
            };
            let v2 = match h2 {
                b'0'..=b'9' => Some(h2 - b'0'),
                b'a'..=b'f' => Some(h2 - b'a' + 10),
                b'A'..=b'F' => Some(h2 - b'A' + 10),
                _ => None,
            };
            if let (Some(a), Some(b)) = (v1, v2) {
                out.push((a << 4) | b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_base64_string(input: &str) -> Option<String> {
    let mut buf = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for b in input.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | (v as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            buf.push((acc >> bits) as u8);
        }
    }
    String::from_utf8(buf).ok()
}

/// A top-level rule inside a stylesheet.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    Style(StyleRule),
    Media(MediaRule),
    Container(ContainerRule),
    Layer(LayerRule),
    Scope(ScopeRule),
    Import(ImportRule),
    FontFace(FontFaceRule),
    /// `@keyframes name { ... }` animation rule.
    Keyframes(KeyframesRule),
    /// `@position-try --name { ... }` anchor fallback option rule.
    PositionTry(PositionTryRule),
    /// `@view-transition { navigation: auto; }` cross-document transition rule.
    ViewTransition(ViewTransitionRule),
    /// `@property --name { syntax: ...; inherits: ...; initial-value: ...; }` CSS Properties and Values API rule.
    Property(Box<PropertyRule>),
}

/// A single keyframe rule inside `@keyframes`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframeRule {
    /// Keyframe offsets as percentages (0.0 = from, 100.0 = to).
    pub offsets: Vec<f32>,
    pub declarations: Vec<Declaration>,
}

/// A complete `@keyframes` at-rule.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframesRule {
    pub name: String,
    pub keyframes: Vec<KeyframeRule>,
}

/// A parsed `@font-face` at-rule describing a downloadable web font.
#[derive(Debug, Clone, PartialEq)]
pub struct FontFaceRule {
    pub font_family: String,
    pub src_url: String,
    pub font_weight: FontWeight,
    pub font_weight_range: Option<(u16, u16)>,
    pub font_style: FontStyle,
    pub font_display: FontDisplay,
}

/// A CSS style rule consisting of a selector list and property declarations.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRule {
    pub selectors: SelectorList,
    pub declarations: Vec<Declaration>,
}

/// An `@media` at-rule wrapping nested style rules.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaRule {
    pub query: String,
    pub rules: Vec<StyleRule>,
}

/// An `@container` at-rule wrapping nested style rules.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerRule {
    pub name: Option<String>,
    pub query: String,
    pub rules: Vec<StyleRule>,
}

/// An `@layer` at-rule wrapping nested style or at-rules.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerRule {
    pub name: Option<String>,
    pub rules: Vec<Rule>,
}

/// An `@scope [(<scope-start>)] [to (<scope-end>)]` at-rule wrapping nested style rules.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeRule {
    pub root: Option<SelectorList>,
    pub limit: Option<SelectorList>,
    pub rules: Vec<Rule>,
}

/// An `@position-try <dashed-ident>` at-rule for CSS Anchor Positioning fallbacks.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionTryRule {
    pub name: String,
    pub declarations: Vec<Declaration>,
}

/// An `@view-transition` at-rule for cross-document / single-page view transitions.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewTransitionRule {
    pub navigation: String,
    pub types: Vec<String>,
}

/// An `@property <custom-property-name>` at-rule (CSS Properties and Values API Level 1).
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRule {
    pub name: String,
    pub syntax: Option<String>,
    pub inherits: bool,
    pub initial_value: Option<Value>,
}

/// An `@import` at-rule with optional layer, supports, scope, and media conditions.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportRule {
    pub url: String,
    pub layer: Option<String>,
    pub supports: Option<String>,
    pub media: Option<String>,
    pub supports_matches: bool,
    pub scope: Option<ScopeRule>,
}

impl ImportRule {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            layer: None,
            supports: None,
            media: None,
            supports_matches: true,
            scope: None,
        }
    }
}
