// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::backend::allocator::Allocator;
use std::collections::HashSet;

/// A descriptor that is not a real dmabuf (the read end of a pipe), which is all the code here asks of one
fn a_fd() -> Arc<OwnedFd> {
    Arc::new(rustix::pipe::pipe().unwrap().0)
}

fn a_dmabuf(planes: &[(u32, u32)], modifier: Modifier, flags: DmabufFlags) -> Dmabuf {
    let mut builder = Dmabuf::builder((16, 8), Fourcc::Argb8888, modifier, flags);
    for &(offset, stride) in planes {
        assert!(builder.add_plane(a_fd(), offset, stride));
    }
    builder.build().expect("a plane was added")
}

#[test]
fn a_dmabuf_without_planes_is_not_built() {
    let builder = Dmabuf::builder((1, 1), Fourcc::Argb8888, Modifier::Linear, DmabufFlags::empty());

    assert!(builder.build().is_none());
}

#[test]
fn a_dmabuf_has_the_planes_it_was_given_in_order() {
    let dmabuf = a_dmabuf(&[(0, 64), (4096, 32)], Modifier::Linear, DmabufFlags::empty());

    assert_eq!(dmabuf.num_planes(), 2);
    assert_eq!(dmabuf.offsets().collect::<Vec<_>>(), [0, 4096]);
    assert_eq!(dmabuf.strides().collect::<Vec<_>>(), [64, 32]);
    assert_eq!(dmabuf.handles().count(), 2);
    assert_eq!((dmabuf.width(), dmabuf.height()), (16, 8));
    assert_eq!(dmabuf.format().code, Fourcc::Argb8888);
}

#[test]
fn a_fifth_plane_is_refused() {
    let mut builder = Dmabuf::builder((1, 1), Fourcc::Argb8888, Modifier::Linear, DmabufFlags::empty());

    for _ in 0..MAX_PLANES {
        assert!(builder.add_plane(a_fd(), 0, 4));
    }

    assert!(!builder.add_plane(a_fd(), 0, 4));
    assert_eq!(builder.build().unwrap().num_planes(), MAX_PLANES);
}

#[test]
fn a_builder_can_take_its_size_and_format_from_a_buffer() {
    let source = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::Y_INVERT);
    let mut builder = Dmabuf::builder_from_buffer(&source, DmabufFlags::INTERLACED);
    builder.add_plane(a_fd(), 0, 4);

    let dmabuf = builder.build().unwrap();

    assert_eq!((dmabuf.width(), dmabuf.height()), (16, 8));
    assert_eq!(dmabuf.flags(), DmabufFlags::INTERLACED);
}

#[test]
fn only_a_vendor_modifier_counts_as_a_modifier() {
    let has = |modifier| a_dmabuf(&[(0, 4)], modifier, DmabufFlags::empty()).has_modifier();

    assert!(!has(Modifier::Invalid));
    assert!(!has(Modifier::Linear));
    assert!(has(Modifier::I915_x_tiled));
}

#[test]
fn the_flags_are_kept_and_y_inverted_follows_its_flag() {
    let plain = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());
    let inverted = a_dmabuf(
        &[(0, 4)],
        Modifier::Linear,
        DmabufFlags::Y_INVERT | DmabufFlags::BOTTOM_FIRST,
    );

    assert!(!plain.y_inverted());
    assert!(inverted.y_inverted());
    assert_eq!(
        inverted.flags(),
        DmabufFlags::Y_INVERT | DmabufFlags::BOTTOM_FIRST
    );
    assert!(!a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::INTERLACED).y_inverted());
}

#[test]
fn a_dmabuf_is_equal_to_its_clones_and_to_nothing_else() {
    let one = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());
    let two = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());

    assert_eq!(one, one.clone());
    assert_ne!(one, two);
    assert_eq!(one.weak(), one.clone().weak());
    assert_ne!(one.weak(), two.weak());
}

// `Dmabuf` has atomics inside, but its `Hash` and `Eq` look only at the address of its `Arc`, which does not
// change: the key cannot move in the set. That is what this test checks.
#[allow(clippy::mutable_key_type)]
#[test]
fn the_hash_of_a_dmabuf_is_the_one_of_its_clones() {
    let one = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());
    let two = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());

    let strong: HashSet<_> = [one.clone(), two.clone(), one.clone()].into_iter().collect();
    let weak: HashSet<_> = [one.weak(), two.weak(), one.weak()].into_iter().collect();

    assert_eq!((strong.len(), weak.len()), (2, 2));
    assert!(strong.contains(&one) && strong.contains(&two));
    assert!(weak.contains(&one.weak()) && weak.contains(&two.weak()));
    let hash = |value: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        value(&mut hasher);
        std::hash::Hasher::finish(&hasher)
    };
    assert_eq!(hash(&|h| one.hash(h)), hash(&|h| one.clone().hash(h)));
    assert_ne!(hash(&|h| one.hash(h)), hash(&|h| two.hash(h)));
    assert_eq!(hash(&|h| one.weak().hash(h)), hash(&|h| one.weak().hash(h)));
    assert_ne!(hash(&|h| one.weak().hash(h)), hash(&|h| two.weak().hash(h)));
}

#[test]
fn a_weak_dmabuf_upgrades_until_the_last_strong_one_is_gone() {
    let dmabuf = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());
    let weak = dmabuf.weak();

    assert!(!weak.is_gone());
    assert_eq!(weak.upgrade(), Some(dmabuf.clone()));
    drop(dmabuf);

    assert!(weak.is_gone());
    assert!(weak.upgrade().is_none());
}

#[cfg(feature = "backend_drm")]
#[test]
fn the_node_of_a_dmabuf_can_be_set_by_the_builder_and_afterwards() {
    use crate::backend::drm::DrmNode;
    let node = DrmNode::from_dev_id(rustix::fs::makedev(226, 0)).expect("a card node");
    let other = DrmNode::from_dev_id(rustix::fs::makedev(226, 1)).expect("a card node");
    let mut builder = Dmabuf::builder((1, 1), Fourcc::Argb8888, Modifier::Linear, DmabufFlags::empty());
    builder.add_plane(a_fd(), 0, 4);
    assert_eq!(
        a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty()).node(),
        None
    );

    builder.set_node(node);
    let dmabuf = builder.build().unwrap();
    assert_eq!(dmabuf.node(), Some(node));

    dmabuf.set_node(other);
    assert_eq!(dmabuf.node(), Some(other));
    dmabuf.set_node(None);
    assert_eq!(dmabuf.node(), None);
}

#[derive(Debug)]
struct Failure;

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "out of memory")
    }
}

impl error::Error for Failure {}

struct Failing;

impl Allocator for Failing {
    type Buffer = Dmabuf;
    type Error = Failure;

    fn create_buffer(&mut self, _: u32, _: u32, _: Fourcc, _: &[Modifier]) -> Result<Dmabuf, Failure> {
        Err(Failure)
    }
}

#[test]
fn an_error_of_the_allocator_is_wrapped_and_says_what_it_was() {
    let error = DmabufAllocator(Failing)
        .create_buffer(1, 1, Fourcc::Argb8888, &[])
        .unwrap_err();

    assert_eq!(error.to_string(), "out of memory");
    assert_eq!(
        error::Error::source(&error).map(|source| source.to_string()),
        Some("out of memory".into())
    );
}

struct Exporting(Dmabuf);

impl Buffer for Exporting {
    fn size(&self) -> Size<i32, BufferCoords> {
        self.0.size()
    }
    fn format(&self) -> Format {
        self.0.format()
    }
}

impl AsDmabuf for Exporting {
    type Error = Failure;
    fn export(&self) -> Result<Dmabuf, Failure> {
        Ok(self.0.clone())
    }
}

struct Wrapping(Dmabuf);

impl Allocator for Wrapping {
    type Buffer = Exporting;
    type Error = Failure;

    fn create_buffer(&mut self, _: u32, _: u32, _: Fourcc, _: &[Modifier]) -> Result<Exporting, Failure> {
        Ok(Exporting(self.0.clone()))
    }
}

#[test]
fn the_allocator_wrapper_exports_the_buffers_it_makes() {
    let dmabuf = a_dmabuf(&[(0, 4)], Modifier::Linear, DmabufFlags::empty());

    let made = DmabufAllocator(Wrapping(dmabuf.clone()))
        .create_buffer(1, 1, Fourcc::Argb8888, &[])
        .unwrap();

    assert_eq!(made, dmabuf);
    assert_eq!(dmabuf.export().unwrap(), dmabuf);
}
