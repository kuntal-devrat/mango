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
        self.resolve_imports_with_cache(base_dir, None, None, env);
    }

    /// Resolves `@import` rules using `data:` URLs, optional local `base_dir`, and/or
    /// an HTTP URL -> CSS cache resolved relative to `base_url`.
    pub fn resolve_imports_with_cache(
        &mut self,
        base_dir: Option<&std::path::Path>,
        base_url: Option<&str>,
        external: Option<&std::collections::HashMap<String, String>>,
        env: Option<&crate::MediaEnvironment>,
    ) {
        let mut visited = std::collections::HashSet::new();
        self.resolve_imports_inner(base_dir, base_url, external, env, &mut visited, 0);
    }

    fn resolve_imports_inner(
        &mut self,
        base_dir: Option<&std::path::Path>,
        base_url: Option<&str>,
        external: Option<&std::collections::HashMap<String, String>>,
        env: Option<&crate::MediaEnvironment>,
        visited: &mut std::collections::HashSet<String>,
        depth: usize,
    ) {
        const MAX_IMPORT_DEPTH: usize = 32;
        let default_env = crate::MediaEnvironment::default();
        let env_ref = env.unwrap_or(&default_env);
        let mut new_rules = Vec::new();
        for rule in self.rules.drain(..) {
            if let Rule::Import(import) = rule {
                if !import.supports_matches {
                    continue;
                }
                if depth >= MAX_IMPORT_DEPTH {
                    continue;
                }
                let canonical_dir = base_dir.and_then(|d| d.canonicalize().ok());
                let trimmed_url = import.url.trim();
                let mut child_base_dir = base_dir.map(|d| d.to_path_buf());
                let mut child_base_url = base_url.map(|s| s.to_string());
                let (import_key, imported_css) = if trimmed_url.starts_with("data:") {
                    (trimmed_url.to_string(), decode_data_url(trimmed_url))
                } else if let Some(ext_map) = external
                    && let Some(resolved) = base_url
                        .and_then(|b| resolve_relative_url_str(b, trimmed_url))
                        .or_else(|| {
                            if trimmed_url.starts_with("http://")
                                || trimmed_url.starts_with("https://")
                            {
                                Some(trimmed_url.to_string())
                            } else {
                                None
                            }
                        })
                    && let Some(css) = ext_map.get(&resolved)
                {
                    child_base_url = Some(resolved.clone());
                    (resolved, Some(css.clone()))
                } else if let Some(dir) = base_dir {
                    let path = dir.join(trimmed_url);
                    let canonical_path = path.canonicalize().ok();
                    if let (Some(cp), Some(cd)) = (&canonical_path, &canonical_dir)
                        && cp.starts_with(cd)
                    {
                        if let Some(parent) = cp.parent() {
                            child_base_dir = Some(parent.to_path_buf());
                        }
                        (
                            cp.to_string_lossy().into_owned(),
                            std::fs::read_to_string(cp).ok(),
                        )
                    } else {
                        (trimmed_url.to_string(), None)
                    }
                } else {
                    (trimmed_url.to_string(), None)
                };

                if !visited.insert(import_key.clone()) {
                    continue;
                }

                if let Some(css) = imported_css {
                    let mut imported_sheet = crate::parser::parse_stylesheet(&css);
                    imported_sheet.resolve_imports_inner(
                        child_base_dir.as_deref(),
                        child_base_url.as_deref(),
                        external,
                        Some(env_ref),
                        visited,
                        depth + 1,
                    );
                    visited.remove(&import_key);
                    let mut content_rules = imported_sheet.rules;
                    if let Some(mut sc) = import.scope {
                        sc.rules = content_rules;
                        content_rules = vec![Rule::Scope(sc)];
                    }
                    if let Some(ref lname) = import.layer {
                        content_rules = vec![Rule::Layer(LayerRule {
                            name: if lname.is_empty() {
                                None
                            } else {
                                Some(lname.clone())
                            },
                            rules: content_rules,
                        })];
                    }
                    if let Some(ref media) = import.media {
                        new_rules.push(Rule::Media(MediaRule {
                            query: media.clone(),
                            rules: content_rules,
                        }));
                    } else {
                        new_rules.extend(content_rules);
                    }
                } else {
                    visited.remove(&import_key);
                    let mut fallback = Vec::new();
                    if let Some(ref lname) = import.layer {
                        fallback.push(Rule::Layer(LayerRule {
                            name: if lname.is_empty() {
                                None
                            } else {
                                Some(lname.clone())
                            },
                            rules: Vec::new(),
                        }));
                    }
                    let media_opt = import.media.clone();
                    fallback.push(Rule::Import(import));
                    if let Some(media) = media_opt {
                        new_rules.push(Rule::Media(MediaRule {
                            query: media,
                            rules: fallback,
                        }));
                    } else {
                        new_rules.extend(fallback);
                    }
                }
            } else {
                new_rules.push(rule);
            }
        }
        self.rules = new_rules;
    }
}

fn resolve_relative_url_str(base: &str, rel: &str) -> Option<String> {
    let rel = rel.trim();
    if rel.is_empty() {
        return None;
    }
    if rel.starts_with("http://") || rel.starts_with("https://") || rel.starts_with("data:") {
        return Some(rel.to_string());
    }
    let scheme_end = base.find("://")?;
    let scheme = &base[..scheme_end];
    let after_scheme = &base[scheme_end + 3..];
    let auth_end = after_scheme.find('/').unwrap_or(after_scheme.len());
    let origin = &base[..scheme_end + 3 + auth_end];
    if let Some(rest) = rel.strip_prefix("//") {
        return Some(format!("{scheme}://{rest}"));
    }
    if rel.starts_with('/') {
        return Some(format!("{origin}{rel}"));
    }
    let base_path = &after_scheme[auth_end..];
    let base_no_qf = base_path.split(['?', '#']).next().unwrap_or(base_path);
    let dir_part = match base_no_qf.rfind('/') {
        Some(idx) => &base_no_qf[..=idx],
        None => "/",
    };
    let (rel_path, rel_suffix) = match rel.find(['?', '#']) {
        Some(idx) => (&rel[..idx], &rel[idx..]),
        None => (rel, ""),
    };
    let mut segs: Vec<&str> = Vec::new();
    let joined_path = format!("{dir_part}{rel_path}");
    for s in joined_path.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            other => segs.push(other),
        }
    }
    Some(format!("{origin}/{}{rel_suffix}", segs.join("/")))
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
    mango_core::base64_decode(input).and_then(|buf| String::from_utf8(buf).ok())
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
    pub unicode_range: Option<String>,
}

/// A CSS style rule consisting of a selector list and property declarations.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRule {
    pub selectors: SelectorList,
    pub declarations: Vec<Declaration>,
}

/// An `@media` at-rule wrapping nested rules (style rules, nested `@layer`, `@scope`, etc.).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaRule {
    pub query: String,
    pub rules: Vec<Rule>,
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
