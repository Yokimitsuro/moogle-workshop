//! One adapter for each of the other PC games. They only differ in their files.

use moogle_adapter_api::ContentProvider;
use moogle_domain::{AssetTarget, Digest, InstallationId, PatchPlan};
use moogle_formats_pc_package::Bundle;
use std::path::Path;

use crate::adapter::{Kh1PcAdapter, OriginalAssetProvider};
use crate::error::Result;
use crate::games::{
    BBS_GAME, BBS_PACKAGES, DDD_GAME, DDD_PACKAGES, KH2_GAME, KH2_PACKAGES, PC_15_PRODUCT,
    PC_28_PRODUCT, RECOM_GAME, RECOM_PACKAGES,
};
use crate::lua_backend;
use crate::pair::{DecodedAssetSummary, PairSummary};
use crate::prepared::PreparedPcHdBuild;
use crate::progress::Observer;

macro_rules! game_adapter {
    ($(#[$doc:meta])* $adapter:ident, $product:expr, $game:expr, $packages:expr) => {
        $(#[$doc])*
        pub struct $adapter(Kh1PcAdapter);

        impl $adapter {
            /// Checks the game's executable and its packages in `language`.
            /// The application must remember `id` for this installation.
            pub fn open(
                root: &Path,
                language: &str,
                id: InstallationId,
                observer: &mut Observer<'_>,
            ) -> Result<Self> {
                Ok(Self(Kh1PcAdapter::open_spec(
                    root, language, id, $product, $game, $packages, observer,
                )?))
            }

            pub fn installation_id(&self) -> InstallationId {
                self.0.installation_id()
            }

            pub fn fingerprint(&self) -> &str {
                self.0.fingerprint()
            }

            pub fn packages(&self) -> Vec<PairSummary> {
                self.0.packages()
            }

            pub fn inspect_asset(&self, base_path: &str) -> Result<Bundle> {
                self.0.inspect_asset(base_path)
            }

            pub fn inspect_decoded_asset(
                &self,
                base_path: &str,
                observer: &mut Observer<'_>,
            ) -> Result<DecodedAssetSummary> {
                self.0.inspect_decoded_asset(base_path, observer)
            }

            pub fn executable_digest(&self) -> Digest {
                self.0.executable_digest()
            }

            pub fn validate_plan(
                &self,
                plan: &PatchPlan,
                observer: &mut Observer<'_>,
            ) -> Result<()> {
                self.0.validate_plan(plan, observer)
            }

            pub fn partition_panacea_overlays(
                &self,
                plan: &PatchPlan,
                prefer_direct_overlays: bool,
                prefer_structured_overlays: bool,
                observer: &mut Observer<'_>,
            ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
                self.0.partition_panacea_overlays(
                    plan,
                    prefer_direct_overlays,
                    prefer_structured_overlays,
                    observer,
                )
            }

            pub fn prepare(
                &self,
                plan: &PatchPlan,
                content: &dyn ContentProvider,
                parent: &Path,
                observer: &mut Observer<'_>,
            ) -> Result<PreparedPcHdBuild> {
                self.0.prepare(plan, content, parent, observer)
            }
        }

        impl OriginalAssetProvider for $adapter {
            fn original_asset_size(&self, source: &AssetTarget) -> Result<u64> {
                self.0.original_decoded_size(source)
            }

            fn read_original_asset(
                &self,
                source: &AssetTarget,
                observer: &mut Observer<'_>,
            ) -> Result<Vec<u8>> {
                self.0.read_original_asset(source, observer)
            }
        }
    };
}

game_adapter!(
    /// Kingdom Hearts Re:Chain of Memories.
    RecomPcAdapter,
    PC_15_PRODUCT,
    RECOM_GAME,
    &RECOM_PACKAGES
);
game_adapter!(
    /// Kingdom Hearts II Final Mix.
    Kh2PcAdapter,
    PC_15_PRODUCT,
    KH2_GAME,
    &KH2_PACKAGES
);
game_adapter!(
    /// Kingdom Hearts Birth by Sleep Final Mix.
    BbsPcAdapter,
    PC_15_PRODUCT,
    BBS_GAME,
    &BBS_PACKAGES
);
game_adapter!(
    /// Kingdom Hearts Dream Drop Distance.
    DddPcAdapter,
    PC_28_PRODUCT,
    DDD_GAME,
    &DDD_PACKAGES
);
