//! Files for the tests. They are never run.

use moogle_adapter_api::{ContentProvider, Observer};
use std::path::Path;

use super::backend_files::BackendFiles;
use super::configuration::{configuration, dispatcher, supported_game};
use super::files::PANACEA_RUNTIME;
use super::inputs::BackendInputs;
use crate::error::Result;
use crate::games::KH1_GAME;

/// It has a valid header and nothing else.
pub(crate) fn synthetic_amd64_dll(marker: u8) -> Vec<u8> {
    let pe_offset = 0x80_usize;
    let optional_size = 0xf0_u16;
    let mut bytes = vec![marker; pe_offset + 24 + usize::from(optional_size)];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
    bytes[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
    bytes[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x8664_u16.to_le_bytes());
    bytes[pe_offset + 6..pe_offset + 8].copy_from_slice(&1_u16.to_le_bytes());
    bytes[pe_offset + 20..pe_offset + 22].copy_from_slice(&optional_size.to_le_bytes());
    bytes[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x2022_u16.to_le_bytes());
    bytes[pe_offset + 24..pe_offset + 26].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes
}

impl BackendFiles {
    pub(crate) fn synthetic(root: &Path) -> Self {
        Self::synthetic_for(root, KH1_GAME)
    }

    pub(crate) fn synthetic_for(root: &Path, game: &str) -> Self {
        let game = supported_game(game).unwrap();
        Self {
            game,
            dll: Some(b"synthetic fixture, never executed".to_vec()),
            panacea: Vec::new(),
            config: configuration(root, game).unwrap().into_bytes(),
            dispatcher: dispatcher(&[("fixture.lua".into(), "function _OnFrame() end".into())])
                .into_bytes(),
            plugins: Vec::new(),
            overlays: Vec::new(),
            plugin_destinations: Vec::new(),
            overlay_destinations: Vec::new(),
            profile_data: None,
            workspace: None,
        }
    }

    pub(crate) fn synthetic_existing(root: &Path) -> Self {
        let mut files = Self::synthetic(root);
        files.dll = None;
        files
    }

    pub(crate) fn synthetic_managed_panacea(
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let panacea = moogle_external_tools::panacea::destinations()
            .map(|destination| {
                let bytes = if destination == PANACEA_RUNTIME {
                    synthetic_amd64_dll(0x31)
                } else {
                    format!("fixture:{destination}").into_bytes()
                };
                (destination.to_owned(), bytes)
            })
            .collect();
        Self::prepare_sources(None, panacea, root, game, inputs, content, observer)
    }
}
