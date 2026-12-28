pub use moogle_product_catalog::KhProduct as SteamProduct;
use moogle_product_catalog::{KH_PRODUCTS, product_by_steam_app_id};

/// The Kingdom Hearts products that Steam sells, with their application ID.
pub fn steam_products() -> impl Iterator<Item = (&'static SteamProduct, &'static str)> {
    let products = KH_PRODUCTS.iter();
    products.filter_map(|product| Some((product, product.steam_app_id?)))
}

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
        assert_eq!(steam_products().count(), 3);
        for (product, app_id) in steam_products() {
            assert_eq!(product_by_app_id(app_id), Some(product));
        }
    }
}
