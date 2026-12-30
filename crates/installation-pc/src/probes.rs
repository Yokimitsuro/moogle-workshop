//! The program that each collection must have.

/// Read-only executable filename rules for one product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductProbe {
    /// Stable Moogle Workshop product ID.
    pub product_id: &'static str,
    /// Alternative collection-level executable paths, relative to the product root.
    pub executable_candidates: &'static [&'static str],
}

/// The only product-root probes performed by the initial manager.
pub const PRODUCT_PROBES: &[ProductProbe] = &[
    ProductProbe {
        product_id: "kh-1.5-2.5",
        executable_candidates: &["KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe"],
    },
    ProductProbe {
        product_id: "kh-2.8",
        executable_candidates: &["KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe"],
    },
    ProductProbe {
        product_id: "kh3",
        executable_candidates: &[
            "KINGDOM HEARTS III.exe",
            "KINGDOM HEARTS III/Binaries/Win64/KINGDOM HEARTS III.exe",
        ],
    },
    ProductProbe {
        product_id: "kh-mom",
        executable_candidates: &["KINGDOM HEARTS Melody of Memory.exe"],
    },
    ProductProbe {
        product_id: "kh-days-port",
        executable_candidates: &["khdays-native.exe"],
    },
    ProductProbe {
        product_id: "kh-coded-port",
        executable_candidates: &["KH coded.exe"],
    },
];

/// Finds the marker probe for one stable product ID.
#[must_use]
pub fn probe_by_product_id(product_id: &str) -> Option<&'static ProductProbe> {
    PRODUCT_PROBES
        .iter()
        .find(|probe| probe.product_id == product_id)
}
