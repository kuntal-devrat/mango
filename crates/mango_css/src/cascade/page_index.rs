use self_cell::self_cell;

use crate::cascade::RuleIndex;
use crate::cascade::media::MediaEnvironment;
use crate::cascade::types::Origin;
use crate::parser::Stylesheet;

self_cell! {
    pub struct PageStyleIndex {
        owner: Vec<Stylesheet>,

        #[covariant]
        dependent: RuleIndex,
    }
}

impl PageStyleIndex {
    pub fn from_stylesheets(stylesheets: Vec<Stylesheet>, env: MediaEnvironment) -> Self {
        Self::new(stylesheets, move |sheets| {
            let refs: Vec<&Stylesheet> = sheets.iter().collect();
            let mut order = 1000;
            RuleIndex::from_stylesheets_with_env(&refs, Origin::Author, &mut order, env)
        })
    }

    pub fn from_stylesheets_with_size(
        stylesheets: Vec<Stylesheet>,
        width: f32,
        height: f32,
    ) -> Self {
        Self::new(stylesheets, move |sheets| {
            let refs: Vec<&Stylesheet> = sheets.iter().collect();
            let mut order = 1000;
            RuleIndex::from_stylesheets_with_size(&refs, Origin::Author, &mut order, width, height)
        })
    }

    pub fn index(&self) -> &RuleIndex<'_> {
        self.borrow_dependent()
    }

    pub fn stylesheet_count(&self) -> usize {
        self.borrow_owner().len()
    }

    pub fn indexed_entry_count(&self) -> usize {
        self.borrow_dependent().indexed_entry_count()
    }
}
