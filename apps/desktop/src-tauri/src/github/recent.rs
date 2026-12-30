use std::sync::Mutex;
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_secs(15 * 60);

/// A list that is kept for some minutes, so opening its page again is immediate and does not use
/// up GitHub's searches.
pub struct Recent<T>(Mutex<Option<(Instant, T)>>);

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T: Clone> Recent<T> {
    pub(crate) fn load(
        &self,
        refresh: bool,
        ask: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let mut recent = self.0.lock().map_err(|error| error.to_string())?;
        if let Some((loaded, list)) = recent.as_ref()
            && !refresh
            && loaded.elapsed() < FRESH
        {
            return Ok(list.clone());
        }
        let list = ask()?;
        *recent = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// The last one, however old it is.
    pub(crate) fn last(&self) -> Result<Option<T>, String> {
        let recent = self.0.lock().map_err(|error| error.to_string())?;
        Ok(recent.as_ref().map(|(_, list)| list.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::Recent;

    #[test]
    fn the_list_is_asked_again_only_when_it_is_needed() {
        let recent = Recent::default();
        assert_eq!(recent.last(), Ok(None));
        assert!(recent.load(false, || Err("offline".into())).is_err());
        assert_eq!(recent.load(false, || Ok(1)), Ok(1));
        assert_eq!(recent.load(false, || panic!("it is recent")), Ok(1));
        assert!(recent.load(true, || Err("offline".into())).is_err());
        assert_eq!(recent.load(true, || Ok(2)), Ok(2));
        assert_eq!(recent.last(), Ok(Some(2)));
    }
}
