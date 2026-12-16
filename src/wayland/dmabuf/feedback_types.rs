// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The types behind the dmabuf feedback

use super::*;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct DmabufFeedbackTranche {
    pub(super) target_device: libc::dev_t,
    pub(super) flags: zwp_linux_dmabuf_feedback_v1::TrancheFlags,
    pub(super) indices: IndexSet<usize>,
    pub(super) version_range: RangeInclusive<u32>,
}

#[derive(Debug)]
pub(super) struct DmabufFeedbackFormatTable {
    pub(super) formats: IndexSet<Format>,
    pub(super) file: SealedFile,
}

#[derive(Debug)]
pub(super) struct DmabufFeedbackInner {
    pub(super) main_device: libc::dev_t,
    pub(super) format_table: DmabufFeedbackFormatTable,
    pub(super) tranches: Vec<DmabufFeedbackTranche>,
}

impl PartialEq for DmabufFeedbackInner {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.main_device == other.main_device
            && self.format_table.formats == other.format_table.formats
            && self.tranches == other.tranches
    }
}

/// Builder for [`DmabufFeedback`]
#[derive(Debug, Clone)]
pub struct DmabufFeedbackBuilder {
    pub(super) main_device: libc::dev_t,
    pub(super) main_tranche: DmabufFeedbackTranche,
    pub(super) formats: IndexSet<Format>,
    pub(super) preferred_tranches: Vec<DmabufFeedbackTranche>,
}

#[derive(Copy, Clone)]
pub(super) struct DmabufFeedbackFormat {
    pub(super) format: u32,
    pub(super) _reserved: u32,
    pub(super) modifier: u64,
}

impl DmabufFeedbackFormat {
    pub(super) fn to_ne_bytes(self) -> [u8; 16] {
        let format: [u8; 4] = self.format.to_ne_bytes();
        let reserved: [u8; 4] = self._reserved.to_ne_bytes();
        let modifier: [u8; 8] = self.modifier.to_ne_bytes();

        [
            format[0],
            format[1],
            format[2],
            format[3],
            reserved[0],
            reserved[1],
            reserved[2],
            reserved[3],
            modifier[0],
            modifier[1],
            modifier[2],
            modifier[3],
            modifier[4],
            modifier[5],
            modifier[6],
            modifier[7],
        ]
    }
}

impl From<Format> for DmabufFeedbackFormat {
    #[inline]
    fn from(format: Format) -> Self {
        DmabufFeedbackFormat {
            format: format.code as u32,
            _reserved: 0,
            modifier: format.modifier.into(),
        }
    }
}
