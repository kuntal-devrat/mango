//! Parsed `@keyframes` rules and style difference detection.

use std::collections::HashMap;

use super::interpolation::{add_value, interpolate_value};
use crate::computed::ComputedStyle;
use crate::parser::{KeyframesRule, Rule, Stylesheet};
use crate::properties::Declaration;
use crate::values::{AnimationComposition, Value};

/// Returns true for properties whose animated value can be honoured by repainting
/// only, without re-running style resolution or layout.
///
/// The list is deliberately explicit: anything not named here (widths, margins,
/// font metrics, flex/grid properties, custom properties, …) is treated as
/// layout-affecting, so an unknown property always falls back to a full relayout.
pub fn is_layout_free_property(property: &str) -> bool {
    // Custom properties can feed into any longhand, so they are never paint-only.
    if property.starts_with("--") {
        return false;
    }
    let name = property
        .strip_prefix("-webkit-")
        .or_else(|| property.strip_prefix("-moz-"))
        .or_else(|| property.strip_prefix("-ms-"))
        .unwrap_or(property);
    match name {
        // Composited properties and the individual transform longhands.
        "transform" | "translate" | "rotate" | "scale" | "opacity"
        // Paint-only colours and effects.
        | "color" | "visibility" | "box-shadow" | "text-shadow" | "filter"
        | "backdrop-filter" | "mix-blend-mode" | "clip-path" | "z-index"
        | "outline-color" | "outline-style" | "outline-width" | "outline-offset"
        | "text-decoration-color" | "text-decoration-style" | "caret-color"
        | "text-emphasis-color" | "border-image" | "border-image-source"
        | "border-image-slice" | "border-image-repeat" | "border-image-outset"
        | "border-radius" | "scrollbar-color" | "will-change"
        // Background painting (the shimmer pattern used by most skeleton UIs).
        | "background" | "background-color" | "background-image"
        | "background-position" | "background-position-x" | "background-position-y"
        | "background-size" | "background-repeat" | "background-attachment"
        | "background-blend-mode" | "background-clip" | "background-origin" => true,
        _ => {
            (name.starts_with("border-") && name.ends_with("-color"))
                || (name.starts_with("border-") && name.ends_with("-radius"))
                || name.starts_with("mask-")
                || name.starts_with("text-emphasis-")
                || name.starts_with("text-decoration-")
        }
    }
}

/// A `@keyframes` rule with offsets normalized to the `0.0..=1.0` range.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keyframes {
    pub name: String,
    /// Keyframes sorted by ascending offset; each holds property → declared value.
    pub frames: Vec<Keyframe>,
}

/// One stop within a [`Keyframes`] rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    /// Normalized offset in `0.0..=1.0`.
    pub offset: f32,
    /// Declared properties at this offset (longhands only, `!important` dropped).
    pub declarations: HashMap<String, Value>,
    /// Optional composite operation for this keyframe (`replace`, `add`, `accumulate`).
    pub composite: Option<AnimationComposition>,
}

impl Keyframes {
    /// Builds a [`Keyframes`] value from a parsed `@keyframes` rule.
    pub fn from_rule(rule: &KeyframesRule) -> Self {
        let mut frames: Vec<Keyframe> = Vec::new();
        for kf in &rule.keyframes {
            let mut declarations: HashMap<String, Value> = HashMap::new();
            let mut composite: Option<AnimationComposition> = None;
            for decl in &kf.declarations {
                // CSS Animations 1 § 3.2: Declarations in keyframe rules cannot be
                // marked !important. A declaration marked !important is ignored.
                if decl.important {
                    continue;
                }
                if decl.name.eq_ignore_ascii_case("animation-composition") {
                    if let Value::Keyword(k) | Value::String(k) = &decl.value {
                        composite = match k.to_ascii_lowercase().as_str() {
                            "add" => Some(AnimationComposition::Add),
                            "accumulate" => Some(AnimationComposition::Accumulate),
                            "replace" => Some(AnimationComposition::Replace),
                            _ => None,
                        };
                    }
                    continue;
                }
                for expanded in
                    Declaration::new(decl.name.clone(), decl.value.clone(), decl.important)
                        .expand_shorthand()
                {
                    declarations.insert(expanded.name.to_string(), expanded.value.clone());
                }
            }
            for offset_pct in &kf.offsets {
                frames.push(Keyframe {
                    offset: (offset_pct / 100.0).clamp(0.0, 1.0),
                    declarations: declarations.clone(),
                    composite,
                });
            }
        }
        frames.sort_by(|a, b| {
            a.offset
                .partial_cmp(&b.offset)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Self {
            name: rule.name.clone(),
            frames,
        }
    }

    /// Returns true if this `@keyframes` definition only mutates properties that
    /// are safe for compositor-only fast paths (i.e. `transform` and/or `opacity`).
    pub fn is_composited_only(&self) -> bool {
        let has_any_decl = self.frames.iter().any(|f| !f.declarations.is_empty());
        has_any_decl
            && self.frames.iter().all(|f| {
                f.declarations
                    .keys()
                    .all(|k| k == "transform" || k == "opacity")
            })
    }

    /// Returns true if this `@keyframes` definition only mutates properties that
    /// cannot change box geometry. Such animations are painted from the existing
    /// layout tree: a shimmer that animates `background-position`, a colour fade
    /// or a box shadow must not force a full style/layout pass on every frame.
    pub fn is_layout_free(&self) -> bool {
        let has_any_decl = self.frames.iter().any(|f| !f.declarations.is_empty());
        has_any_decl
            && self
                .frames
                .iter()
                .all(|f| f.declarations.keys().all(|k| is_layout_free_property(k)))
    }

    /// Samples this rule at `progress` (0.0..=1.0), returning interpolated
    /// declared values keyed by property name.
    pub fn sample(&self, progress: f32) -> HashMap<String, Value> {
        self.sample_with_composition(progress, None, AnimationComposition::Replace, None)
    }

    /// Samples this rule at `progress` (0.0..=1.0) with underlying styles for
    /// resolving CSS-wide keywords like `revert-layer` and `revert`.
    pub fn sample_with_underlying(
        &self,
        progress: f32,
        underlying: Option<&HashMap<String, Value>>,
    ) -> HashMap<String, Value> {
        self.sample_with_composition(progress, underlying, AnimationComposition::Replace, None)
    }

    /// Samples this rule at `progress` (can extrapolate <0 or >1) with underlying styles
    /// and composition mode (`replace`, `add`, `accumulate`).
    pub fn sample_with_composition(
        &self,
        progress: f32,
        underlying: Option<&HashMap<String, Value>>,
        default_composition: AnimationComposition,
        parent: Option<&ComputedStyle>,
    ) -> HashMap<String, Value> {
        let resolve_revert = |prop: &str, val: &Value| -> Value {
            if let Value::Keyword(k) = val {
                if k.eq_ignore_ascii_case("revert-layer") || k.eq_ignore_ascii_case("revert") {
                    if let Some(und) = underlying {
                        if let Some(v) = und.get(prop) {
                            return v.clone();
                        }
                    }
                } else if k.eq_ignore_ascii_case("initial") || k.eq_ignore_ascii_case("unset") {
                    if prop.starts_with("margin")
                        || prop.starts_with("padding")
                        || prop.starts_with("border-")
                    {
                        return Value::Length(crate::values::Length::Px(0.0));
                    }
                    if prop == "top" || prop == "left" || prop == "right" || prop == "bottom" {
                        return Value::Length(crate::values::Length::Auto);
                    }
                    if prop == "opacity" {
                        return Value::Number(1.0);
                    }
                    if prop == "color" {
                        return Value::Color(mango_core::Color::BLACK);
                    }
                } else if k.eq_ignore_ascii_case("inherit") {
                    if let Some(p) = parent {
                        if prop == "margin-top"
                            || (prop == "margin"
                                && p.margin_top == p.margin_right
                                && p.margin_top == p.margin_bottom
                                && p.margin_top == p.margin_left)
                        {
                            return Value::Length(p.margin_top);
                        }
                        if prop == "margin-right" {
                            return Value::Length(p.margin_right);
                        }
                        if prop == "margin-bottom" {
                            return Value::Length(p.margin_bottom);
                        }
                        if prop == "margin-left" {
                            return Value::Length(p.margin_left);
                        }
                        if prop == "padding-top"
                            || (prop == "padding"
                                && p.padding_top == p.padding_right
                                && p.padding_top == p.padding_bottom
                                && p.padding_top == p.padding_left)
                        {
                            return Value::Length(p.padding_top);
                        }
                        if prop == "padding-right" {
                            return Value::Length(p.padding_right);
                        }
                        if prop == "padding-bottom" {
                            return Value::Length(p.padding_bottom);
                        }
                        if prop == "padding-left" {
                            return Value::Length(p.padding_left);
                        }
                        if prop == "top" {
                            return Value::Length(p.top);
                        }
                        if prop == "right" {
                            return Value::Length(p.right);
                        }
                        if prop == "bottom" {
                            return Value::Length(p.bottom);
                        }
                        if prop == "left" {
                            return Value::Length(p.left);
                        }
                        if prop == "opacity" {
                            return Value::Number(p.opacity);
                        }
                        if prop == "color" {
                            return Value::Color(p.color);
                        }
                        if prop == "font-size" {
                            return Value::Length(crate::values::Length::Px(p.font_size));
                        }
                    } else if let Some(und) = underlying {
                        if let Some(v) = und.get(prop) {
                            return v.clone();
                        }
                    }
                    if prop == "top" || prop == "right" || prop == "bottom" || prop == "left" {
                        return Value::Length(crate::values::Length::Auto);
                    }
                }
            }
            val.clone()
        };

        if self.frames.is_empty() {
            return HashMap::new();
        }

        // Synthesize implicit 0% / 100% boundary frames by reference without cloning `self.frames`.
        let virtual_start = Keyframe {
            offset: 0.0,
            declarations: HashMap::new(),
            composite: None,
        };
        let virtual_end = Keyframe {
            offset: 1.0,
            declarations: HashMap::new(),
            composite: None,
        };
        let mut frames_refs: smallvec::SmallVec<[&Keyframe; 8]> =
            smallvec::SmallVec::with_capacity(self.frames.len() + 2);
        if self.frames.first().is_some_and(|f| f.offset > 0.0) {
            frames_refs.push(&virtual_start);
        }
        frames_refs.extend(self.frames.iter());
        if self.frames.last().is_some_and(|f| f.offset < 1.0) {
            frames_refs.push(&virtual_end);
        }

        let get_underlying_prop = |prop: &str| -> Option<Value> {
            if let Some(und) = underlying {
                if let Some(v) = und.get(prop) {
                    return Some(v.clone());
                }
                if prop.starts_with("margin-") {
                    if let Some(v) = und.get("margin") {
                        return Some(v.clone());
                    }
                } else if prop == "margin" {
                    if let Some(v) = und.get("margin-top") {
                        return Some(v.clone());
                    }
                } else if prop.starts_with("padding-") {
                    if let Some(v) = und.get("padding") {
                        return Some(v.clone());
                    }
                } else if prop == "padding" {
                    if let Some(v) = und.get("padding-top") {
                        return Some(v.clone());
                    }
                }
            }
            // CSS Cascade 4 § 2 / Web Animations 1 § 4.3.4: If a property has no cascaded
            // value, its underlying value falls back to the property's initial value.
            match prop {
                "position" => Some(Value::Keyword("static".to_string())),
                "top" | "left" | "right" | "bottom" => {
                    Some(Value::Length(crate::values::Length::Auto))
                }
                "opacity" => Some(Value::Number(1.0)),
                "color" => Some(Value::Color(mango_core::Color::BLACK)),
                "z-index" => Some(Value::Keyword("auto".to_string())),
                "visibility" => Some(Value::Keyword("visible".to_string())),
                p if p.starts_with("margin")
                    || p.starts_with("padding")
                    || p.starts_with("border-") =>
                {
                    Some(Value::Length(crate::values::Length::Px(0.0)))
                }
                _ => None,
            }
        };

        let get_effective = |frame: &Keyframe, prop: &str| -> Option<Value> {
            if let Some(raw) = frame.declarations.get(prop) {
                let val = resolve_revert(prop, raw);
                let comp = frame.composite.unwrap_or(default_composition);
                if comp == AnimationComposition::Add || comp == AnimationComposition::Accumulate {
                    if let Some(und) = get_underlying_prop(prop) {
                        return Some(add_value(&und, &val));
                    }
                }
                Some(val)
            } else {
                get_underlying_prop(prop)
            }
        };

        let (before, after, t) = match frames_refs.as_slice() {
            [] => return HashMap::new(),
            [only] => {
                let mut out = HashMap::new();
                for prop in only.declarations.keys() {
                    if let Some(val) = get_effective(only, prop) {
                        out.insert(prop.clone(), val);
                    }
                }
                return out;
            }
            [first, second, ..] if progress <= first.offset => {
                let span = second.offset - first.offset;
                let t = if span.abs() < f32::EPSILON {
                    0.0
                } else {
                    (progress - first.offset) / span
                };
                (*first, *second, t)
            }
            [.., prev, last] if progress >= last.offset => {
                let span = last.offset - prev.offset;
                let t = if span.abs() < f32::EPSILON {
                    1.0
                } else {
                    (progress - prev.offset) / span
                };
                (*prev, *last, t)
            }
            slice => {
                let first = slice[0];
                let b = slice
                    .iter()
                    .copied()
                    .rfind(|f| f.offset <= progress)
                    .unwrap_or(first);
                let a = slice
                    .iter()
                    .copied()
                    .find(|f| f.offset >= progress)
                    .or_else(|| slice.last().copied())
                    .unwrap_or(first);
                let span = a.offset - b.offset;
                let t = if span.abs() < f32::EPSILON {
                    0.0
                } else {
                    (progress - b.offset) / span
                };
                (b, a, t)
            }
        };

        let mut all_props: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for f in &self.frames {
            for p in f.declarations.keys() {
                all_props.insert(p.as_str());
            }
        }

        let mut out: HashMap<String, Value> = HashMap::with_capacity(all_props.len());
        for prop in all_props {
            let eff_a = get_effective(before, prop);
            let eff_b = get_effective(after, prop);

            match (eff_a, eff_b) {
                (Some(a), Some(b)) => {
                    let interp = if prop.starts_with("contain-intrinsic") {
                        interpolate_contain_intrinsic_value(&a, &b, t)
                    } else {
                        interpolate_value(&a, &b, t)
                    };
                    if let Some(v) = interp {
                        out.insert(prop.to_string(), v);
                    } else if t < 0.5 {
                        out.insert(prop.to_string(), a);
                    } else {
                        out.insert(prop.to_string(), b);
                    }
                }
                (Some(a), None) => {
                    out.insert(prop.to_string(), a);
                }
                (None, Some(b)) => {
                    out.insert(prop.to_string(), b);
                }
                (None, None) => {}
            }
        }
        out
    }
}

fn interpolate_contain_intrinsic_value(a: &Value, b: &Value, t: f32) -> Option<Value> {
    let parse_pair = crate::properties::validation::parse_contain_intrinsic_pair;
    let ((wa, wl_a), (ha, hl_a)) = parse_pair(a)?;
    let ((wb, wl_b), (hb, hl_b)) = parse_pair(b)?;
    if wa != wb || ha != hb {
        return None;
    }
    let interp_axis = |la: Option<crate::values::Length>,
                       lb: Option<crate::values::Length>|
     -> Option<Option<crate::values::Length>> {
        match (la, lb) {
            (Some(x), Some(y)) => {
                let v = super::interpolation::interpolate_length(x, y, t);
                let clamped = match v {
                    crate::values::Length::Px(px) => crate::values::Length::Px(px.max(0.0)),
                    other => other,
                };
                Some(Some(clamped))
            }
            (None, None) => Some(None),
            _ => None,
        }
    };
    let w_res = interp_axis(wl_a, wl_b)?;
    let h_res = interp_axis(hl_a, hl_b)?;
    let mut items = Vec::new();
    let push_axis = |is_auto: bool, len: Option<crate::values::Length>, out: &mut Vec<Value>| {
        if is_auto {
            out.push(Value::Keyword("auto".to_string()));
        }
        match len {
            Some(l) => out.push(Value::Length(l)),
            None => out.push(Value::Keyword("none".to_string())),
        }
    };
    push_axis(wa, w_res, &mut items);
    push_axis(ha, h_res, &mut items);
    Some(Value::List(items))
}

/// Collects every `@keyframes` rule from a set of stylesheets into a lookup map.
///
/// Later definitions win, matching the CSS cascade for `@keyframes`.
pub fn collect_keyframes<'a, I>(sheets: I) -> HashMap<String, Keyframes>
where
    I: IntoIterator<Item = &'a Stylesheet>,
{
    let mut map: HashMap<String, Keyframes> = HashMap::new();
    for sheet in sheets {
        collect_from_rules(&sheet.rules, &mut map);
    }
    map
}

fn collect_from_rules(rules: &[Rule], map: &mut HashMap<String, Keyframes>) {
    for rule in rules {
        if let Rule::Keyframes(kf) = rule {
            map.insert(kf.name.clone(), Keyframes::from_rule(kf));
        }
    }
}

/// Returns true when `prop`'s value differs between the two computed styles.
pub fn property_differs(a: &ComputedStyle, b: &ComputedStyle, prop: &str) -> bool {
    match prop {
        "opacity" => a.opacity != b.opacity,
        "transform" => a.transform() != b.transform(),
        "color" => a.color != b.color,
        "background-color" => a.background_color != b.background_color,
        "border-color" => {
            a.border_top_color != b.border_top_color
                || a.border_right_color != b.border_right_color
                || a.border_bottom_color != b.border_bottom_color
                || a.border_left_color != b.border_left_color
        }
        "width" => a.width != b.width,
        "height" => a.height != b.height,
        "min-width" => a.min_width != b.min_width,
        "min-height" => a.min_height != b.min_height,
        "max-width" => a.max_width != b.max_width,
        "max-height" => a.max_height != b.max_height,
        "margin" => {
            a.margin_top != b.margin_top
                || a.margin_right != b.margin_right
                || a.margin_bottom != b.margin_bottom
                || a.margin_left != b.margin_left
        }
        "padding" => {
            a.padding_top != b.padding_top
                || a.padding_right != b.padding_right
                || a.padding_bottom != b.padding_bottom
                || a.padding_left != b.padding_left
        }
        "top" => a.top != b.top,
        "right" => a.right != b.right,
        "bottom" => a.bottom != b.bottom,
        "left" => a.left != b.left,
        "font-size" => a.font_size != b.font_size,
        "letter-spacing" => a.letter_spacing() != b.letter_spacing(),
        "word-spacing" => a.word_spacing() != b.word_spacing(),
        "text-indent" => a.text_indent() != b.text_indent(),
        "border-width" => {
            a.border_top_width != b.border_top_width
                || a.border_right_width != b.border_right_width
                || a.border_bottom_width != b.border_bottom_width
                || a.border_left_width != b.border_left_width
        }
        "border-radius" => a.border_radius() != b.border_radius(),
        "box-shadow" => a.box_shadow() != b.box_shadow(),
        "text-shadow" => a.text_shadow() != b.text_shadow(),
        "filter" => a.filter() != b.filter(),
        "flex-basis" => a.flex_basis() != b.flex_basis(),
        "flex-grow" => a.flex_grow() != b.flex_grow(),
        "flex-shrink" => a.flex_shrink() != b.flex_shrink(),
        "gap" => a.row_gap() != b.row_gap() || a.column_gap() != b.column_gap(),
        "outline-width" => a.outline_width() != b.outline_width(),
        "outline-offset" => a.outline_offset() != b.outline_offset(),
        "aspect-ratio" => a.aspect_ratio() != b.aspect_ratio(),
        _ => false,
    }
}

/// Convenience: builds the display-time animation name list for a style.
pub fn animation_names(style: &ComputedStyle) -> Vec<String> {
    style.animations().iter().map(|a| a.name.clone()).collect()
}

/// Returns true when this style declares any transition that could animate.
pub fn has_transitions(style: &ComputedStyle) -> bool {
    style
        .transitions()
        .iter()
        .any(|t| t.duration_ms > 0.0 || t.delay_ms > 0.0)
}

/// Returns true when the style declares any runnable animation.
pub fn has_animations(style: &ComputedStyle) -> bool {
    style
        .animations()
        .iter()
        .any(|a| !a.name.is_empty() && !a.name.eq_ignore_ascii_case("none"))
}
