use mango_core::Atom;

use super::super::node::{DomError, ElementData, Node, NodeData, NodeDirtyFlags, NodeId};
use super::Document;

impl Document {
    /// Creates an Element node in the document arena, automatically interning
    /// its tag name and attribute keys into the document's interner.
    ///
    /// Tag names and attribute keys are stored lowercased per HTML spec
    /// (foreign SVG/MathML case adjustments are re-applied so `viewBox`,
    /// `linearGradient`, etc. keep their canonical casing).
    pub fn create_element(&mut self, tag_name: &str, attributes: Vec<(Atom, String)>) -> NodeId {
        let default_ns =
            if self.content_type == "text/html" || self.content_type == "application/xhtml+xml" {
                Some("http://www.w3.org/1999/xhtml")
            } else {
                None
            };
        let tag = if self.content_type.is_empty() || self.content_type == "text/html" {
            tag_name.to_ascii_lowercase()
        } else {
            tag_name.to_string()
        };
        self.create_element_ns(default_ns, &tag, attributes)
    }

    /// Creates an Element node with an explicit namespace in the document arena.
    pub fn create_element_ns(
        &mut self,
        namespace: Option<&str>,
        tag_name: &str,
        attributes: Vec<(Atom, String)>,
    ) -> NodeId {
        let lower_tag: std::borrow::Cow<'_, str> =
            if tag_name.bytes().any(|b| b.is_ascii_uppercase()) {
                std::borrow::Cow::Owned(tag_name.to_ascii_lowercase())
            } else {
                std::borrow::Cow::Borrowed(tag_name)
            };
        if lower_tag == "map" {
            self.has_image_maps = true;
        }
        if lower_tag == "svg" {
            self.has_svg_elements = true;
        }
        // Re-apply SVG tag-name adjustment so foreign elements keep canonical case.
        let stored_tag: Atom = Atom::from(match lower_tag.as_ref() {
            "altglyph" => "altGlyph",
            "altglyphdef" => "altGlyphDef",
            "altglyphitem" => "altGlyphItem",
            "animatecolor" => "animateColor",
            "animatemotion" => "animateMotion",
            "animatetransform" => "animateTransform",
            "clippath" => "clipPath",
            "feblend" => "feBlend",
            "fecolormatrix" => "feColorMatrix",
            "fecomponenttransfer" => "feComponentTransfer",
            "fecomposite" => "feComposite",
            "feconvolvematrix" => "feConvolveMatrix",
            "fediffuselighting" => "feDiffuseLighting",
            "fedisplacementmap" => "feDisplacementMap",
            "fedistantlight" => "feDistantLight",
            "fedropshadow" => "feDropShadow",
            "feflood" => "feFlood",
            "fefunca" => "feFuncA",
            "fefuncb" => "feFuncB",
            "fefuncg" => "feFuncG",
            "fefuncr" => "feFuncR",
            "fegaussianblur" => "feGaussianBlur",
            "feimage" => "feImage",
            "femerge" => "feMerge",
            "femergenode" => "feMergeNode",
            "femorphology" => "feMorphology",
            "feoffset" => "feOffset",
            "fepointlight" => "fePointLight",
            "fespecularlighting" => "feSpecularLighting",
            "fespotlight" => "feSpotLight",
            "fetile" => "feTile",
            "feturbulence" => "feTurbulence",
            "foreignobject" => "foreignObject",
            "glyphref" => "glyphRef",
            "lineargradient" => "linearGradient",
            "radialgradient" => "radialGradient",
            "textpath" => "textPath",
            _ => tag_name,
        });
        // Lowercase attribute keys, re-applying SVG attribute adjustments.
        let mut lowered_attrs: Vec<(Atom, String)> = Vec::with_capacity(attributes.len());
        for (k, v) in attributes {
            let lk: std::borrow::Cow<'_, str> = if k.bytes().any(|b| b.is_ascii_uppercase()) {
                std::borrow::Cow::Owned(k.to_ascii_lowercase())
            } else {
                std::borrow::Cow::Borrowed(&*k)
            };
            let stored_k: Atom = match lk.as_ref() {
                "attributename" => Atom::from("attributeName"),
                "attributetype" => Atom::from("attributeType"),
                "basefrequency" => Atom::from("baseFrequency"),
                "baseprofile" => Atom::from("baseProfile"),
                "calcmode" => Atom::from("calcMode"),
                "clippathunits" => Atom::from("clipPathUnits"),
                "diffuseconstant" => Atom::from("diffuseConstant"),
                "edgemode" => Atom::from("edgeMode"),
                "filterunits" => Atom::from("filterUnits"),
                "glyphref" => Atom::from("glyphRef"),
                "gradienttransform" => Atom::from("gradientTransform"),
                "gradientunits" => Atom::from("gradientUnits"),
                "kernelmatrix" => Atom::from("kernelMatrix"),
                "kernelunitlength" => Atom::from("kernelUnitLength"),
                "keypoints" => Atom::from("keyPoints"),
                "keysplines" => Atom::from("keySplines"),
                "keytimes" => Atom::from("keyTimes"),
                "lengthadjust" => Atom::from("lengthAdjust"),
                "limitingconeangle" => Atom::from("limitingConeAngle"),
                "markerheight" => Atom::from("markerHeight"),
                "markerunits" => Atom::from("markerUnits"),
                "markerwidth" => Atom::from("markerWidth"),
                "maskcontentunits" => Atom::from("maskContentUnits"),
                "maskunits" => Atom::from("maskUnits"),
                "numoctaves" => Atom::from("numOctaves"),
                "pathlength" => Atom::from("pathLength"),
                "patterncontentunits" => Atom::from("patternContentUnits"),
                "patterntransform" => Atom::from("patternTransform"),
                "patternunits" => Atom::from("patternUnits"),
                "pointsatx" => Atom::from("pointsAtX"),
                "pointsaty" => Atom::from("pointsAtY"),
                "pointsatz" => Atom::from("pointsAtZ"),
                "preservealpha" => Atom::from("preserveAlpha"),
                "preserveaspectratio" => Atom::from("preserveAspectRatio"),
                "primitiveunits" => Atom::from("primitiveUnits"),
                "refx" => Atom::from("refX"),
                "refy" => Atom::from("refY"),
                "repeatcount" => Atom::from("repeatCount"),
                "repeatdur" => Atom::from("repeatDur"),
                "requiredextensions" => Atom::from("requiredExtensions"),
                "requiredfeatures" => Atom::from("requiredFeatures"),
                "specularconstant" => Atom::from("specularConstant"),
                "specularexponent" => Atom::from("specularExponent"),
                "spreadmethod" => Atom::from("spreadMethod"),
                "startoffset" => Atom::from("startOffset"),
                "stddeviation" => Atom::from("stdDeviation"),
                "stitchtiles" => Atom::from("stitchTiles"),
                "surfacescale" => Atom::from("surfaceScale"),
                "systemlanguage" => Atom::from("systemLanguage"),
                "tablevalues" => Atom::from("tableValues"),
                "targetx" => Atom::from("targetX"),
                "targety" => Atom::from("targetY"),
                "textlength" => Atom::from("textLength"),
                "viewbox" => Atom::from("viewBox"),
                "viewtarget" => Atom::from("viewTarget"),
                "xchannelselector" => Atom::from("xChannelSelector"),
                "ychannelselector" => Atom::from("yChannelSelector"),
                "zoomandpan" => Atom::from("zoomAndPan"),
                _ if matches!(lk, std::borrow::Cow::Borrowed(_)) => k,
                _ => Atom::from(lk.as_ref()),
            };
            lowered_attrs.push((stored_k, v));
        }
        let id_val = lowered_attrs.iter().find_map(|(k, v)| {
            if k.eq_ignore_ascii_case("id") {
                Some(v.clone())
            } else {
                None
            }
        });
        let template_contents = if lower_tag == "template" {
            Some(self.create_fragment())
        } else {
            None
        };
        let mut elem_data = ElementData {
            tag_name: stored_tag,
            attributes: lowered_attrs,
            namespace: namespace.filter(|s| !s.is_empty()).map(Atom::from),
            shadow_root: None,
            shadow_root_mode: None,
            shadow_root_clonable: false,
            shadow_root_delegates_focus: false,
            template_contents,
            is_hovered: false,
            is_active: false,
            id_hash: None,
            class_hashes: smallvec::SmallVec::new(),
        };
        elem_data.refresh_selector_hashes();

        let node_id = self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Element(elem_data),
            dirty_flags: NodeDirtyFlags::CLEAN,
        });

        if let Some(id_str) = id_val {
            self.elements_by_id.entry(id_str).or_default().push(node_id);
        }

        node_id
    }

    /// Creates a `DocumentFragment` node in the document arena.
    pub fn create_fragment(&mut self) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::DocumentFragment,
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Creates a new `Document` node in the document arena (e.g. for `document.cloneNode`).
    pub fn create_document_node(&mut self) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Document,
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Returns the template content `DocumentFragment` for a `<template>` node, if any.
    pub fn template_contents(&self, node_id: NodeId) -> Option<NodeId> {
        if let Some(node) = self.get(node_id)
            && let NodeData::Element(el) = &node.data
        {
            return el.template_contents;
        }
        None
    }

    /// Gets or creates a template content `DocumentFragment` for a `<template>` element.
    pub fn get_or_create_template_contents(&mut self, node_id: NodeId) -> NodeId {
        if let Some(contents) = self.template_contents(node_id) {
            return contents;
        }
        let frag = self.create_fragment();
        if let Some(node) = self.get_mut(node_id)
            && let NodeData::Element(el) = &mut node.data
        {
            el.template_contents = Some(frag);
        }
        frag
    }

    /// Sets the template content `DocumentFragment` for a `<template>` element.
    pub fn set_template_contents(&mut self, node_id: NodeId, contents: NodeId) {
        if let Some(node) = self.get_mut(node_id)
            && let NodeData::Element(el) = &mut node.data
        {
            el.template_contents = Some(contents);
        }
    }

    /// Returns `true` when the node is a `DocumentFragment`.
    pub fn is_document_fragment(&self, node_id: NodeId) -> bool {
        matches!(
            self.get(node_id).map(|n| &n.data),
            Some(NodeData::DocumentFragment)
        )
    }

    /// Attaches a shadow root (as a DocumentFragment) to an element node.
    ///
    /// Returns `None` (error) if the host already has a shadow root,
    /// is not an element, or is unknown — it never overwrites an existing root.
    pub fn attach_shadow(&mut self, host_id: NodeId) -> Option<NodeId> {
        self.attach_shadow_with_options(host_id, "open", false, false)
    }

    /// Attaches a shadow root with mode ("open" | "closed") and options flags.
    pub fn attach_shadow_with_options(
        &mut self,
        host_id: NodeId,
        mode: &str,
        clonable: bool,
        delegates_focus: bool,
    ) -> Option<NodeId> {
        // Check host exists and is an element without an existing shadow root.
        match self.get(host_id) {
            None => return None,
            Some(n) => match &n.data {
                NodeData::Element(el) => {
                    if el.shadow_root.is_some() {
                        return None;
                    }
                }
                _ => return None,
            },
        }
        let shadow_fragment = self.create_fragment();
        if let Some(host_node) = self.get_mut(host_id)
            && let NodeData::Element(el) = &mut host_node.data
        {
            // Re-check under mutable borrow (no overwrite on race).
            if el.shadow_root.is_some() {
                return None;
            }
            let actual_host_id = host_node.id;
            el.shadow_root = Some(shadow_fragment);
            el.shadow_root_mode = Some(mode.to_ascii_lowercase());
            el.shadow_root_clonable = clonable;
            el.shadow_root_delegates_focus = delegates_focus;
            self.shadow_hosts.insert(shadow_fragment, actual_host_id);
            self.mark_structure_dirty(actual_host_id);
            return Some(shadow_fragment);
        }
        None
    }

    /// Result-based variant returning [`DomError`] on failure.
    pub fn try_attach_shadow(&mut self, host_id: NodeId) -> Result<NodeId, DomError> {
        match self.get(host_id) {
            None => Err(DomError::NotFoundError),
            Some(n) => match &n.data {
                NodeData::Element(el) if el.shadow_root.is_some() => {
                    Err(DomError::HierarchyRequestError)
                }
                NodeData::Element(_) => Ok(self
                    .attach_shadow(host_id)
                    .ok_or(DomError::HierarchyRequestError)?),
                _ => Err(DomError::HierarchyRequestError),
            },
        }
    }

    /// Returns the shadow root attached to an element node, if any.
    pub fn get_shadow_root(&self, host_id: NodeId) -> Option<NodeId> {
        if let Some(node) = self.get(host_id)
            && let NodeData::Element(el) = &node.data
        {
            return el.shadow_root;
        }
        None
    }

    /// Returns the shadow root mode attached to an element node, if any.
    pub fn get_shadow_root_mode(&self, host_id: NodeId) -> Option<&str> {
        if let Some(node) = self.get(host_id)
            && let NodeData::Element(el) = &node.data
        {
            return el.shadow_root_mode.as_deref();
        }
        None
    }

    /// Returns the host element for a given shadow root fragment ID, if any.
    pub fn get_host_for_shadow_root(&self, sr_id: NodeId) -> Option<NodeId> {
        self.shadow_hosts.get(&sr_id).copied().or_else(|| {
            self.shadow_hosts.iter().find_map(|(sr, host)| {
                if sr.raw() == sr_id.raw() {
                    Some(*host)
                } else {
                    None
                }
            })
        })
    }

    /// Finds the nearest enclosing shadow root fragment ID for a given node, if it is inside a shadow tree.
    pub fn get_enclosing_shadow_root(&self, mut curr: NodeId) -> Option<NodeId> {
        while let Some(parent) = self.get(curr).and_then(|n| n.parent) {
            curr = parent;
        }
        if self.is_document_fragment(curr) && self.shadow_hosts.contains_key(&curr) {
            Some(curr)
        } else {
            None
        }
    }

    /// Returns `true` if the node resides within a shadow DOM tree.
    pub fn is_in_shadow_tree(&self, node_id: NodeId) -> bool {
        self.get_enclosing_shadow_root(node_id).is_some()
    }

    /// Creates a Text node in the document arena.
    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Text(text.to_string()),
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Creates a Comment node in the document arena.
    pub fn create_comment(&mut self, comment: &str) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Comment(comment.to_string()),
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Creates a DocumentType node in the document arena.
    pub fn create_doctype(&mut self, name: &str, public_id: &str, system_id: &str) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::DocumentType {
                name: name.to_string(),
                public_id: public_id.to_string(),
                system_id: system_id.to_string(),
            },
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }
}
