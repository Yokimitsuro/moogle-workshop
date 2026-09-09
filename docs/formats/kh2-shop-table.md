# KH2 shop table

Status: independently specified experimental subset.

KH2 stores shops, inventories, products, and the valid-product list together in
the `shop` entry of `03system.bin`. Moogle Workshop accepts this recipe only for
the exact BAR selector `(kind: 2, name: shop)`.

## Validated binary layout

The little-endian 16-byte header contains the `TZSH` identifier, file type `7`,
three unsigned 16-bit counts, and the unsigned 32-bit offset of the valid-item
table. It is followed by 24-byte shop records, 8-byte inventory records, 2-byte
product item IDs, any existing bytes before the declared valid-item offset, and
2-byte valid-product item IDs through end of file.

Every count and offset is checked before indexing. Duplicate shop IDs,
truncated regions, an invalid header, an out-of-bounds valid-item offset, and an
odd-length valid-item region reject the complete patch.

## Declarative patch

The accepted YAML keys are `ShopEntryHelpers`, `InventoryEntryHelpers`,
`ProductEntryHelpers`, and `ValidProductEntryHelpers`. Their documented fields
and integer widths are validated strictly. Unknown or missing fields fail.

Shops are selected by `ShopID`; an unknown ID appends in source order.
Inventory and product helpers select their explicit zero-based index. An index
may replace an existing record or append exactly at the current count, but it
cannot create gaps. Reserved bytes of existing shop and inventory records, and
the original bytes before the valid-item table, are preserved.

After composition, every shop inventory range and every inventory product range
must be in bounds. Every product reachable from an inventory must also occur in
the valid-product list because an omitted valid item can crash the game. The
result is rebuilt only after all checks succeed.

Patch input is limited to 1 MiB, output to 8 MiB, and a document to 4,096 total
helper records. Cancellation is checked while parsing and applying records.
Multiple patches compose from low to high profile priority in transaction-owned
staging; failure or cancellation leaves the installation unchanged.

## Portable package representation

```toml
[[variants.operations]]
kind = "transform"
target = { path = "03system.bin" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "shop" }
action = { kind = "list_patch", table = "kh2_shop", source = "content/shop.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Root shop actions, other targets, and other BAR selectors are rejected before
staging.
