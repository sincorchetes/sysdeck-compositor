// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! An element with every answer set by the test, that keeps the calls to draw, for the tests of the
//! elements that wrap another element

use std::cell::RefCell;

use super::*;
use crate::{
    backend::renderer::{
        Color32F, Renderer,
        element::Kind,
        test::{DummyError, DummyFrame, DummyRenderer},
        utils::CommitCounter,
    },
    utils::Transform,
};

type Area = Rectangle<i32, Physical>;

/// What `draw` was called with
#[derive(Debug, PartialEq)]
pub(super) struct Drawn {
    pub src: Rectangle<f64, Buffer>,
    pub dst: Area,
    pub damage: Vec<Area>,
    pub opaque: Vec<Area>,
}

#[derive(Debug)]
pub(super) struct Probe {
    pub id: Id,
    pub commit: CommitCounter,
    pub src: Rectangle<f64, Buffer>,
    pub geometry: Area,
    pub transform: Transform,
    pub damage: Vec<Area>,
    pub opaque: Vec<Area>,
    pub alpha: f32,
    pub kind: Kind,
    pub effect: bool,
    pub color: Color32F,
    pub drawn: RefCell<Vec<Drawn>>,
    pub captured: RefCell<Vec<(Rectangle<f64, Buffer>, Area)>>,
}

impl Probe {
    /// An element at `geometry` that shows `src` of its buffer, with nothing damaged and nothing opaque
    pub fn new(geometry: Area, src: Rectangle<f64, Buffer>) -> Self {
        Self {
            id: Id::new(),
            commit: CommitCounter::from(7usize),
            src,
            geometry,
            transform: Transform::Normal,
            damage: Vec::new(),
            opaque: Vec::new(),
            alpha: 1.0,
            kind: Kind::Unspecified,
            effect: false,
            color: Color32F::new(0.1, 0.2, 0.3, 1.0),
            drawn: RefCell::new(Vec::new()),
            captured: RefCell::new(Vec::new()),
        }
    }
}

pub(super) fn area(x: i32, y: i32, w: i32, h: i32) -> Area {
    Rectangle::new((x, y).into(), (w, h).into())
}

impl Element for Probe {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.src
    }

    fn geometry(&self, _scale: Scale<f64>) -> Area {
        self.geometry
    }

    fn transform(&self) -> Transform {
        self.transform
    }

    fn damage_since(&self, _scale: Scale<f64>, _commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.damage.iter().copied().collect()
    }

    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.opaque.iter().copied().collect()
    }

    fn alpha(&self) -> f32 {
        self.alpha
    }

    fn kind(&self) -> Kind {
        self.kind
    }

    fn is_framebuffer_effect(&self) -> bool {
        self.effect
    }
}

impl RenderElement<DummyRenderer> for Probe {
    fn draw(
        &self,
        _frame: &mut DummyFrame,
        src: Rectangle<f64, Buffer>,
        dst: Area,
        damage: &[Area],
        opaque_regions: &[Area],
        _cache: Option<&UserDataMap>,
    ) -> Result<(), DummyError> {
        self.drawn.borrow_mut().push(Drawn {
            src,
            dst,
            damage: damage.to_vec(),
            opaque: opaque_regions.to_vec(),
        });
        Ok(())
    }

    fn underlying_storage(&self, _renderer: &mut DummyRenderer) -> Option<UnderlyingStorage<'_>> {
        Some(UnderlyingStorage::SolidColor(self.color))
    }

    fn capture_framebuffer(
        &self,
        _frame: &mut DummyFrame,
        src: Rectangle<f64, Buffer>,
        dst: Area,
        _cache: &UserDataMap,
    ) -> Result<(), DummyError> {
        self.captured.borrow_mut().push((src, dst));
        Ok(())
    }
}

/// Runs `test` with a frame of the dummy renderer
pub(super) fn with_frame(test: impl FnOnce(&mut DummyRenderer, &mut DummyFrame)) {
    use crate::backend::renderer::test::DummyFramebuffer;
    let mut renderer = DummyRenderer;
    let mut target = DummyFramebuffer;
    let mut other = DummyRenderer;
    let mut frame = other
        .render(&mut target, (10, 10).into(), Transform::Normal)
        .unwrap();
    test(&mut renderer, &mut frame);
}
