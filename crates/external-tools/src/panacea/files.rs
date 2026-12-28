//! The files of the Panacea release that the application installs.

/// The games load this file when they start. With Proton `DBGHELP.dll` breaks the `imagehlp.dll`
/// of Wine, which needs the complete one, so Panacea takes the place of another file.
pub const RUNTIME_DESTINATION: &str = if cfg!(target_os = "linux") {
    "version.dll"
} else {
    "DBGHELP.dll"
};

pub(super) struct File {
    /// The path inside the ZIP.
    pub(super) source: &'static str,
    /// The path in the game folder.
    pub(super) destination: &'static str,
    pub(super) size: u64,
    pub(super) sha256: &'static str,
}

pub(super) const FILES: [File; 14] = [
    File {
        source: "openkh/Apps/OpenKH.Panacea.dll",
        destination: RUNTIME_DESTINATION,
        size: 400_384,
        sha256: "ea8eb87b45194927898e3084aecb5f36d3b4c1e2bfd7262b85c11d3e603b52ea",
    },
    File {
        source: "openkh/Apps/avcodec-vgmstream-59.dll",
        destination: "dependencies/avcodec-vgmstream-59.dll",
        size: 2_450_432,
        sha256: "4d6cf54e7b3c26ef06e95bdb515a10d1e1bed3ec1ffd87ec3e5c4fbcd2a883f6",
    },
    File {
        source: "openkh/Apps/avformat-vgmstream-59.dll",
        destination: "dependencies/avformat-vgmstream-59.dll",
        size: 1_305_600,
        sha256: "0dde66ea268cccb67b1aa219c1ce879602b839e561a79a00c8215e2688f1a4b2",
    },
    File {
        source: "openkh/Apps/avutil-vgmstream-57.dll",
        destination: "dependencies/avutil-vgmstream-57.dll",
        size: 1_792_000,
        sha256: "a999856c17cfdce3c22b92b6640a7ada6c4ab4c3c6841a863770b72fa0bc19b4",
    },
    File {
        source: "openkh/Apps/bass.dll",
        destination: "dependencies/bass.dll",
        size: 257_536,
        sha256: "4bbb323f48fa7ea549abd59ecfc30e71b574d20f52e295b7e3ebf19f07f53efe",
    },
    File {
        source: "openkh/Apps/bass_vgmstream.dll",
        destination: "dependencies/bass_vgmstream.dll",
        size: 2_309_120,
        sha256: "1612c3500436302e0fc3c6e9b1f359c8d38f52304c59d2ae0aeadd12207caabc",
    },
    File {
        source: "openkh/Apps/libatrac9.dll",
        destination: "dependencies/libatrac9.dll",
        size: 308_736,
        sha256: "fe82f1ae13a798337e03942c35351997c23caadb5eb0c6b7a2dc2a521ed8b02e",
    },
    File {
        source: "openkh/Apps/libcelt-0061.dll",
        destination: "dependencies/libcelt-0061.dll",
        size: 110_628,
        sha256: "542254723d9100f91cbf18e41c4aff80287c22a9859e9e545c413d984df440ad",
    },
    File {
        source: "openkh/Apps/libcelt-0110.dll",
        destination: "dependencies/libcelt-0110.dll",
        size: 105_132,
        sha256: "bfcc51d865bb3b6a2793381bf535f23ec423feb722b46333fa8556ccdcafa61a",
    },
    File {
        source: "openkh/Apps/libg719_decode.dll",
        destination: "dependencies/libg719_decode.dll",
        size: 156_160,
        sha256: "aad61f205ce1f1b61285f6b37b90a331ec8c6ae2f94f361714dc21a12c236960",
    },
    File {
        source: "openkh/Apps/libmpg123-0.dll",
        destination: "dependencies/libmpg123-0.dll",
        size: 420_235,
        sha256: "db9eb1d91b8eb9f47b0968201dbf6c51a9627e539a78afd9ad5f59c5d18fe4df",
    },
    File {
        source: "openkh/Apps/libspeex-1.dll",
        destination: "dependencies/libspeex-1.dll",
        size: 129_630,
        sha256: "04dbc85fcec6c54671535bf39937a70f2dd040a81ad670a0b84de6ca17b39bff",
    },
    File {
        source: "openkh/Apps/libvorbis.dll",
        destination: "dependencies/libvorbis.dll",
        size: 287_232,
        sha256: "5f330a20b19b3c70dc43eedcc95891e65940fca04a77155c573efcdd4c2ca665",
    },
    File {
        source: "openkh/Apps/swresample-vgmstream-4.dll",
        destination: "dependencies/swresample-vgmstream-4.dll",
        size: 729_600,
        sha256: "688a81d31ef98a9a6143e1075b2f4c5b79bdfa51e7a14d50d662a0e916dac739",
    },
];

pub fn destinations() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|file| file.destination)
}
