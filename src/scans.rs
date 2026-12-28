// The one piece of state the pages keep between requests: the last Wi-Fi scan.
//
// A scan momentarily drops the link the browser is talking over, so the scan
// runs as a form post and the page that follows reads the result from here
// instead of scanning again. Stale results are ignored rather than shown as
// current.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::host::wifi::Network;

pub struct ScanCache<T> {
    slot: Mutex<Option<(Instant, T)>>,
}

impl<T: Clone> ScanCache<T> {
    pub const fn new() -> ScanCache<T> {
        ScanCache {
            slot: Mutex::new(None),
        }
    }

    pub fn put(&self, value: T) {
        if let Ok(mut slot) = self.slot.lock() {
            *slot = Some((Instant::now(), value));
        }
    }

    /// Change what is kept without making it look newer than the scan was.
    pub fn edit(&self, change: impl FnOnce(&mut T)) {
        if let Ok(mut slot) = self.slot.lock() {
            if let Some((_, value)) = slot.as_mut() {
                change(value);
            }
        }
    }

    pub fn get(&self, ttl: Duration) -> Option<T> {
        let slot = self.slot.lock().ok()?;
        let (at, value) = slot.as_ref()?;
        (at.elapsed() <= ttl).then(|| value.clone())
    }
}

pub static WIFI: ScanCache<Vec<Network>> = ScanCache::new();

/// How long a scan stays worth showing: one page load plus a refresh.
pub const WIFI_TTL: Duration = Duration::from_secs(180);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_honours_ttl() {
        let cache = ScanCache::new();
        assert!(cache.get(Duration::from_secs(10)).is_none());
        cache.put(vec![Network {
            ssid: "home".into(),
            signal: -50,
            ..Network::default()
        }]);
        assert_eq!(
            cache
                .get(Duration::from_secs(10))
                .map(|networks| networks.len()),
            Some(1)
        );
        // An already-expired ttl must not hand back the old value.
        assert!(cache.get(Duration::ZERO).is_none());
    }

    #[test]
    fn an_edit_keeps_the_scans_age() {
        let cache = ScanCache::new();
        cache.put(vec![1, 2]);
        cache.edit(|list| list.retain(|n| *n != 1));
        assert_eq!(cache.get(Duration::from_secs(10)), Some(vec![2]));
        assert!(cache.get(Duration::ZERO).is_none(), "still the old scan");
        ScanCache::<Vec<u8>>::new().edit(|list| list.clear());
    }
}
