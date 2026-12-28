//! Where the artwork of each theme comes from. No image is part of this repository.

/// A rectangle in the pixels of the source image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

const fn crop(x: u32, y: u32, width: u32, height: u32) -> Crop {
    Crop {
        x,
        y,
        width,
        height,
    }
}

/// How the PC launcher package identifies one of its own pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asset {
    Path(&'static str),
    /// MD5 path key of a picture whose path is not known.
    Key(u128),
}

/// A picture inside the launcher package of an installed collection.
#[derive(Debug, Clone, Copy)]
pub struct LauncherArt {
    /// File name of the HED/PKG pair, without its extension.
    pub package: &'static str,
    pub asset: Asset,
    pub crop: Crop,
}

/// A public picture, used when the installed games do not provide one.
#[derive(Debug, Clone, Copy)]
pub enum PublicSource {
    /// Library image of a Steam product: Steam's own local copy first, its public server otherwise.
    Steam { app_id: u32 },
    /// A fixed address. A digest is required when the site can be edited by its visitors.
    Address {
        url: &'static str,
        sha256: Option<&'static str>,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct PublicArt {
    pub source: PublicSource,
    /// `None` keeps the whole picture.
    pub crop: Option<Crop>,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeArt {
    pub theme: &'static str,
    pub launcher: Option<LauncherArt>,
    pub public: PublicArt,
}

const KH_1_5_2_5: u32 = 2_552_430;
const KH_2_8: u32 = 2_552_440;
const KH3: u32 = 2_552_450;

const fn mare(path: &'static str, crop: Crop) -> Option<LauncherArt> {
    Some(LauncherArt {
        package: "Mare",
        asset: Asset::Path(path),
        crop,
    })
}

const fn launcher28(asset: Asset, crop: Crop) -> Option<LauncherArt> {
    Some(LauncherArt {
        package: "Launcher28",
        asset,
        crop,
    })
}

const fn steam(app_id: u32, crop: Crop) -> PublicArt {
    PublicArt {
        source: PublicSource::Steam { app_id },
        crop: Some(crop),
    }
}

pub const THEME_ART: &[ThemeArt] = &[
    ThemeArt {
        theme: "moogle",
        launcher: None,
        public: PublicArt {
            source: PublicSource::Address {
                url: "https://kh.wiki.gallery/images/e/e9/Moogle_KHIII.png",
                sha256: Some("0e8872eb7f500230462cc6f19471c4d5493e20fc99a5040ad79a0793f34ca357"),
            },
            crop: None,
        },
    },
    ThemeArt {
        theme: "kh1",
        launcher: mare("bg/themes/en/thumbnail_L_kh1.tm2", crop(690, 28, 394, 592)),
        public: steam(KH_1_5_2_5, crop(770, 90, 200, 230)),
    },
    ThemeArt {
        theme: "com",
        launcher: mare(
            "bg/themes/en/thumbnail_L_recom.tm2",
            crop(660, 28, 424, 592),
        ),
        public: steam(KH_1_5_2_5, crop(1056, 96, 200, 230)),
    },
    ThemeArt {
        theme: "kh2",
        launcher: mare("bg/themes/en/thumbnail_L_kh2.tm2", crop(690, 28, 394, 592)),
        public: steam(KH_1_5_2_5, crop(1200, 236, 200, 230)),
    },
    ThemeArt {
        theme: "days",
        launcher: mare("bg/themes/en/thumbnail_L_days.tm2", crop(690, 28, 394, 592)),
        public: steam(KH_1_5_2_5, crop(920, 240, 200, 230)),
    },
    ThemeArt {
        theme: "bbs",
        launcher: mare("bg/themes/en/thumbnail_L_bbs.tm2", crop(660, 28, 424, 592)),
        public: steam(KH_1_5_2_5, crop(1476, 260, 220, 220)),
    },
    ThemeArt {
        theme: "coded",
        launcher: mare(
            "bg/themes/en/thumbnail_L_recoded.tm2",
            crop(620, 28, 464, 592),
        ),
        public: steam(KH_1_5_2_5, crop(1336, 100, 210, 220)),
    },
    ThemeArt {
        theme: "ddd",
        launcher: launcher28(
            Asset::Path("bg/themes/jp/thumbnail_L_kh2.tm2"),
            crop(250, 20, 540, 536),
        ),
        public: steam(KH_2_8, crop(764, 124, 256, 300)),
    },
    ThemeArt {
        theme: "kh02",
        launcher: launcher28(
            Asset::Key(0x50a2_f8b0_b374_099f_b173_7b91_1df4_7c19),
            crop(650, 24, 560, 720),
        ),
        public: steam(KH_2_8, crop(1430, 164, 256, 280)),
    },
    ThemeArt {
        theme: "chi",
        launcher: launcher28(
            Asset::Path("bg/themes/en/thumbnail_L_recoded.tm2"),
            crop(300, 594, 670, 536),
        ),
        public: steam(KH_2_8, crop(1096, 160, 250, 300)),
    },
    ThemeArt {
        theme: "kh3",
        launcher: None,
        public: steam(KH3, crop(960, 60, 720, 560)),
    },
    ThemeArt {
        theme: "dark-road",
        launcher: None,
        public: PublicArt {
            source: PublicSource::Address {
                url: "https://kh.wiki.gallery/images/8/84/Key_Art_KHDR.png",
                sha256: Some("0a421be94eb3ffa6596345d88df0bb2f58d382d648520be0e1ecddf604138f84"),
            },
            crop: Some(crop(60, 84, 660, 620)),
        },
    },
    ThemeArt {
        theme: "melody",
        launcher: None,
        public: PublicArt {
            source: PublicSource::Address {
                url: "https://assets.nintendo.com/image/upload/w_1920/q_auto/store/software/switch/70010000030586/0e5b67229e94d1258b2dd907045cffa244f39e604bfeaf59b79e721e4ea99998",
                sha256: None,
            },
            crop: Some(crop(180, 390, 820, 690)),
        },
    },
    ThemeArt {
        theme: "missing-link",
        launcher: None,
        public: PublicArt {
            source: PublicSource::Address {
                url: "https://kh.wiki.gallery/images/0/06/Promotional_Art_01_KHML.png",
                sha256: Some("f09bfb0490782ad7877569f8edca13124dd7c9c0116fe77c79ffc3202c5eb934"),
            },
            crop: Some(crop(20, 860, 700, 676)),
        },
    },
];
