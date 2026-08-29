pub use moogle_product_catalog::KhProduct as SteamProduct;
use moogle_product_catalog::{KH_PRODUCTS, product_by_steam_app_id};

/// All three official Kingdom Hearts Steam products.
pub const KH_STEAM_PRODUCTS: &[SteamProduct] = KH_PRODUCTS;

/// Finds a known product without accepting arbitrary application identifiers.
#[must_use]
pub fn product_by_app_id(app_id: &str) -> Option<&'static SteamProduct> {
    product_by_steam_app_id(app_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_lookup_resolves_each_product() {
        for product in KH_STEAM_PRODUCTS {
            assert_eq!(product_by_app_id(product.steam_app_id), Some(product));
        }
    }
}
