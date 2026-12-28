use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_domain::ContentRef;
use std::io::Write;

pub(super) struct Provider(pub(super) &'static [u8]);

impl ContentProvider for Provider {
    fn copy_to(
        &self,
        _: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        writer.write_all(self.0)?;
        Ok(())
    }
}

pub(super) struct PathProvider(pub(super) &'static [(&'static str, &'static [u8])]);

impl ContentProvider for PathProvider {
    fn copy_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        let bytes = self
            .0
            .iter()
            .find_map(|(path, bytes)| (content.path.as_str() == *path).then_some(*bytes))
            .expect("test content must be registered");
        writer.write_all(bytes)?;
        Ok(())
    }
}

pub(super) struct OwnedProvider(pub(super) Vec<u8>);

impl ContentProvider for OwnedProvider {
    fn copy_to(
        &self,
        _: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        writer.write_all(&self.0)?;
        Ok(())
    }
}

pub(super) struct MapProvider(pub(super) Vec<(String, Vec<u8>)>);

impl ContentProvider for MapProvider {
    fn copy_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        let bytes = self
            .0
            .iter()
            .find_map(|(path, bytes)| (content.path.as_str() == path).then_some(bytes))
            .expect("test content must be registered");
        writer.write_all(bytes)?;
        Ok(())
    }
}
