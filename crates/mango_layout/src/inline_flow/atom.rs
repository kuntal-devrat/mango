use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use mango_css::computed::ComputedStyle;
use smol_str::SmolStr;

use crate::box_tree::LayoutBox;

/// An atomic inline fragment kind: either text (word/space), an atomic box (inline-block/replaced), or a forced line break.
#[derive(Debug, Clone)]
pub enum InlineAtomKind {
    Text { text: SmolStr, is_space: bool },
    AtomicBox(Box<LayoutBox>),
    OutOfFlow(Box<LayoutBox>),
    Float(Box<LayoutBox>),
    LineBreak { is_br: bool },
    WordBreakOpportunity,
    SoftHyphen,
    Spacing,
}

/// An atomic inline fragment (a word, a whitespace gap, or an inline element box).
#[derive(Debug, Clone)]
pub struct InlineAtom {
    pub kind: InlineAtomKind,
    pub style: Arc<ComputedStyle>,
    pub width: f32,
    pub height: f32,
    pub link_target: Option<SmolStr>,
    pub link_frame: Option<SmolStr>,
    pub owner_inline_id: Option<mango_html::dom::NodeId>,
}

impl InlineAtom {
    pub fn is_space(&self) -> bool {
        match &self.kind {
            InlineAtomKind::Text { is_space, .. } => *is_space,
            InlineAtomKind::AtomicBox(_)
            | InlineAtomKind::OutOfFlow(_)
            | InlineAtomKind::Float(_)
            | InlineAtomKind::LineBreak { .. }
            | InlineAtomKind::WordBreakOpportunity
            | InlineAtomKind::SoftHyphen
            | InlineAtomKind::Spacing => false,
        }
    }
}

const MAX_POOLED_ATOM_VECS: usize = 8;
const MAX_POOLED_ATOM_CAP: usize = 512;

thread_local! {
    static ATOM_VEC_POOL: RefCell<Vec<Vec<InlineAtom>>> =
        RefCell::new(Vec::with_capacity(MAX_POOLED_ATOM_VECS));
}

fn acquire_atom_vec() -> Vec<InlineAtom> {
    ATOM_VEC_POOL.with(|pool| {
        if let Ok(mut p) = pool.try_borrow_mut()
            && let Some(mut v) = p.pop()
        {
            v.clear();
            return v;
        }
        Vec::with_capacity(16)
    })
}

fn release_atom_vec(mut v: Vec<InlineAtom>) {
    v.clear();
    if v.capacity() > MAX_POOLED_ATOM_CAP {
        return;
    }
    ATOM_VEC_POOL.with(|pool| {
        if let Ok(mut p) = pool.try_borrow_mut()
            && p.len() < MAX_POOLED_ATOM_VECS
        {
            p.push(v);
        }
    });
}

/// RAII wrapper around a pooled `Vec<InlineAtom>` that returns its capacity on drop.
pub(crate) struct PooledAtomVec(Vec<InlineAtom>);

impl PooledAtomVec {
    pub(crate) fn acquire() -> Self {
        Self(acquire_atom_vec())
    }

    pub(crate) fn into_queue(mut self) -> PooledAtomQueue {
        let v = std::mem::take(&mut self.0);
        PooledAtomQueue(VecDeque::from(v))
    }
}

impl Deref for PooledAtomVec {
    type Target = Vec<InlineAtom>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for PooledAtomVec {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Drop for PooledAtomVec {
    fn drop(&mut self) {
        let v = std::mem::take(&mut self.0);
        if v.capacity() > 0 {
            release_atom_vec(v);
        }
    }
}

/// RAII wrapper around a pooled `VecDeque<InlineAtom>` that returns its backing `Vec` on drop.
pub(crate) struct PooledAtomQueue(VecDeque<InlineAtom>);

impl Deref for PooledAtomQueue {
    type Target = VecDeque<InlineAtom>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for PooledAtomQueue {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Drop for PooledAtomQueue {
    fn drop(&mut self) {
        let mut q = std::mem::take(&mut self.0);
        if q.capacity() > 0 {
            q.clear();
            release_atom_vec(Vec::from(q));
        }
    }
}
