//! Bounded O(1) cache with dual entry/byte limits, 2-random recency eviction,
//! and an isolated oversized-entry ring.
//!
//! Lookup hashes a borrowed query without allocating. Eviction picks two random
//! slots and drops the older `last_used`, which stays O(1) and avoids full-cache
//! LRU thrashing when a window holds more texts than the limit. Entries larger
//! than `max_entry_bytes` live in a 2-slot oversized ring so one very long text
//! cannot push out normal UI labels.

use std::collections::HashMap;
use std::mem::size_of;

/// A stored cache key that can be matched against a borrowed query `Q` without
/// allocating.
pub(crate) trait CacheKey<Q: ?Sized> {
    fn matches(&self, query: &Q) -> bool;
    /// Heap bytes owned by this key (excluding `size_of::<Self>()`).
    fn key_bytes(&self) -> usize;
}

struct Slot<K, V> {
    hash: u64,
    key: K,
    value: V,
    last_used: u64,
    bytes: usize,
}

pub(crate) struct BoundedCache<K, V> {
    slots: Vec<Slot<K, V>>,
    index: HashMap<u64, usize>,
    bytes: usize,
    oversized: Vec<Slot<K, V>>,
    oversized_bytes: usize,
    tick: u64,
    rng: u64,
    max_entries: usize,
    max_bytes: usize,
    max_entry_bytes: usize,
    oversized_max_bytes: usize,
}

impl<K, V> BoundedCache<K, V> {
    pub(crate) fn new(
        max_entries: usize,
        max_bytes: usize,
        max_entry_bytes: usize,
        oversized_max_bytes: usize,
    ) -> Self {
        assert!(max_entries > 0, "BoundedCache requires max_entries > 0");
        Self {
            slots: Vec::new(),
            index: HashMap::new(),
            bytes: 0,
            oversized: Vec::new(),
            oversized_bytes: 0,
            tick: 0,
            rng: 0x9E37_79B9_7F4A_7C15,
            max_entries,
            max_bytes,
            max_entry_bytes,
            oversized_max_bytes,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.slots.clear();
        self.index.clear();
        self.bytes = 0;
        self.oversized.clear();
        self.oversized_bytes = 0;
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn len(&self) -> usize {
        self.slots.len() + self.oversized.len()
    }

    /// Total tracked bytes held in the main table and oversized ring,
    /// including `HashMap` bucket overhead.
    #[cfg(test)]
    pub(crate) fn held_bytes(&self) -> usize {
        let table = self.index.capacity() * 8 / 7 * (size_of::<(u64, usize)>() + 1);
        let spare_slots = (self.slots.capacity() - self.slots.len()) * size_of::<Slot<K, V>>();
        self.bytes + self.oversized_bytes + table + spare_slots
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    fn next_rand(&mut self) -> usize {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x as usize
    }

    pub(crate) fn get_mut<Q: ?Sized>(&mut self, hash: u64, query: &Q) -> Option<&mut V>
    where
        K: CacheKey<Q>,
    {
        if let Some(pos) = self
            .oversized
            .iter()
            .position(|slot| slot.hash == hash && slot.key.matches(query))
        {
            let tick = self.next_tick();
            let slot = &mut self.oversized[pos];
            slot.last_used = tick;
            return Some(&mut slot.value);
        }
        let &idx = self.index.get(&hash)?;
        if !self.slots[idx].key.matches(query) {
            return None;
        }
        let tick = self.next_tick();
        let slot = &mut self.slots[idx];
        slot.last_used = tick;
        Some(&mut slot.value)
    }

    fn remove_slot(&mut self, idx: usize) {
        let removed = self.slots.swap_remove(idx);
        self.bytes -= removed.bytes;
        self.index.remove(&removed.hash);
        if idx < self.slots.len() {
            let moved_hash = self.slots[idx].hash;
            self.index.insert(moved_hash, idx);
        }
    }

    fn remove_oversized_by_hash(&mut self, hash: u64) {
        if let Some(pos) = self.oversized.iter().position(|slot| slot.hash == hash) {
            let removed = self.oversized.swap_remove(pos);
            self.oversized_bytes -= removed.bytes;
        }
    }

    fn evict_one(&mut self) {
        let len = self.slots.len();
        if len == 0 {
            return;
        }
        let victim = if len == 1 {
            0
        } else {
            let a = self.next_rand() % len;
            let mut b = self.next_rand() % len;
            if a == b {
                b = (b + 1) % len;
            }
            if self.slots[a].last_used <= self.slots[b].last_used {
                a
            } else {
                b
            }
        };
        self.remove_slot(victim);
    }

    pub(crate) fn insert<Q: ?Sized>(
        &mut self,
        hash: u64,
        key: K,
        value: V,
        value_bytes: usize,
    ) -> &mut V
    where
        K: CacheKey<Q>,
    {
        let entry_bytes = size_of::<Slot<K, V>>() + key.key_bytes() + value_bytes;
        let tick = self.next_tick();
        if let Some(&existing) = self.index.get(&hash) {
            self.remove_slot(existing);
        }
        self.remove_oversized_by_hash(hash);

        if entry_bytes > self.max_entry_bytes {
            while !self.oversized.is_empty()
                && (self.oversized.len() >= 2
                    || self.oversized_bytes + entry_bytes > self.oversized_max_bytes)
            {
                let oldest = self
                    .oversized
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, slot)| slot.last_used)
                    .map(|(i, _)| i)
                    .expect("oversized is non-empty");
                let removed = self.oversized.swap_remove(oldest);
                self.oversized_bytes -= removed.bytes;
            }
            self.oversized_bytes += entry_bytes;
            self.oversized.push(Slot {
                hash,
                key,
                value,
                last_used: tick,
                bytes: entry_bytes,
            });
            return &mut self.oversized.last_mut().expect("just pushed").value;
        }

        while self.slots.len() >= self.max_entries
            || (self.bytes + entry_bytes > self.max_bytes && !self.slots.is_empty())
        {
            self.evict_one();
        }
        let idx = self.slots.len();
        self.bytes += entry_bytes;
        self.slots.push(Slot {
            hash,
            key,
            value,
            last_used: tick,
            bytes: entry_bytes,
        });
        self.index.insert(hash, idx);
        &mut self.slots[idx].value
    }
}

#[cfg(test)]
mod tests {
    use super::{BoundedCache, CacheKey};

    struct StrKey(String);

    impl CacheKey<str> for StrKey {
        fn matches(&self, query: &str) -> bool {
            self.0 == query
        }

        fn key_bytes(&self) -> usize {
            self.0.len()
        }
    }

    #[test]
    fn hash_collision_never_returns_wrong_entry_and_replaces_cleanly() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(8, 4096, 1024, 2048);
        cache.insert(42, StrKey("alpha".into()), 1, 16);
        assert_eq!(cache.get_mut(42, "alpha"), Some(&mut 1));
        assert_eq!(cache.get_mut(42, "beta"), None);

        cache.insert(42, StrKey("beta".into()), 2, 16);
        assert_eq!(cache.get_mut(42, "alpha"), None);
        assert_eq!(cache.get_mut(42, "beta"), Some(&mut 2));
        assert_eq!(cache.slots.len(), 1);
        assert_eq!(cache.index.len(), 1);
    }

    #[test]
    fn oversized_ring_isolates_huge_entries_and_caps_count_and_bytes() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(16, 4096, 200, 600);
        for i in 0..5 {
            let k = format!("k{i}");
            cache.insert(i as u64 + 1, StrKey(k), i as u32, 16);
        }
        assert_eq!(cache.slots.len(), 5);

        // Two oversized entries within oversized_max_bytes (each ~250 B <= 600 B).
        cache.insert(100, StrKey("big1".into()), 100, 220);
        cache.insert(101, StrKey("big2".into()), 101, 220);
        assert_eq!(cache.slots.len(), 5, "normal entries must not be evicted");
        assert_eq!(cache.oversized.len(), 2);

        // A third oversized entry drops the older of the two.
        let _ = cache.get_mut(101, "big2");
        cache.insert(102, StrKey("big3".into()), 102, 220);
        assert_eq!(cache.oversized.len(), 2);
        assert_eq!(cache.get_mut(100, "big1"), None);
        assert_eq!(cache.get_mut(101, "big2"), Some(&mut 101));
        assert_eq!(cache.get_mut(102, "big3"), Some(&mut 102));

        // One single entry larger than oversized_max_bytes still fits alone.
        cache.insert(103, StrKey("huge".into()), 103, 900);
        assert_eq!(cache.oversized.len(), 1);
        assert_eq!(cache.get_mut(103, "huge"), Some(&mut 103));
        assert_eq!(cache.slots.len(), 5, "normal entries remain untouched");
    }

    #[test]
    fn swap_remove_keeps_index_and_byte_invariants_across_evictions() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(4, 4096, 1024, 2048);
        for i in 0..50u64 {
            let k = format!("key-{i}");
            cache.insert(i, StrKey(k), i as u32, 32);
            assert!(cache.slots.len() <= 4);
            assert_eq!(cache.index.len(), cache.slots.len());
            let sum: usize = cache.slots.iter().map(|s| s.bytes).sum();
            assert_eq!(cache.bytes, sum);
            for (idx, slot) in cache.slots.iter().enumerate() {
                assert_eq!(cache.index.get(&slot.hash), Some(&idx));
            }
        }
    }

    #[test]
    fn eviction_drops_older_entry_not_newest() {
        // With 2 slots, 2-random always compares slot 0 and slot 1, so it must
        // deterministically drop the older `last_used` entry and keep the newer one.
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(2, 4096, 1024, 2048);
        cache.insert(1, StrKey("old".into()), 1, 16);
        cache.insert(2, StrKey("new".into()), 2, 16);
        cache.insert(3, StrKey("newest".into()), 3, 16);
        assert_eq!(
            cache.get_mut(1, "old"),
            None,
            "oldest entry must be evicted"
        );
        assert_eq!(
            cache.get_mut(2, "new"),
            Some(&mut 2),
            "newer entry must survive eviction"
        );
        assert_eq!(cache.get_mut(3, "newest"), Some(&mut 3));

        // Touching "new" makes it newer than "newest"; inserting "fourth" drops "newest".
        let _ = cache.get_mut(2, "new");
        cache.insert(4, StrKey("fourth".into()), 4, 16);
        assert_eq!(cache.get_mut(3, "newest"), None);
        assert_eq!(cache.get_mut(2, "new"), Some(&mut 2));
        assert_eq!(cache.get_mut(4, "fourth"), Some(&mut 4));
    }

    #[test]
    fn main_table_enforces_byte_limit() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(1000, 1024, 512, 2048);
        for i in 0..20u64 {
            let k = format!("entry-{i}");
            cache.insert(i + 1, StrKey(k), i as u32, 200);
        }
        assert!(
            cache.bytes <= 1024,
            "main table exceeded byte limit: {} > 1024",
            cache.bytes
        );
        assert!(
            cache.slots.len() < 10,
            "main table did not evict by bytes: len={}",
            cache.slots.len()
        );
    }

    #[test]
    fn growing_text_5000_times_by_one_char_drops_old_versions() {
        // Production plain-shaped limits: 4,096 main entries / 8 MiB main /
        // 512 KiB threshold / 24 MiB large pool.
        let mut cache: BoundedCache<StrKey, u32> =
            BoundedCache::new(4_096, 8 << 20, 512 << 10, 24 << 20);
        let mut s = String::with_capacity(5_000);
        for i in 1..=5_000usize {
            s.push('a');
            // ~128 bytes per CJK char shaped -> 5,000 versions would total ~1.6 GiB.
            cache.insert(i as u64, StrKey(s.clone()), i as u32, i * 128);
        }
        assert!(
            cache.bytes <= 8 << 20,
            "main pool exceeded 8 MiB: {}",
            cache.bytes
        );
        assert!(
            cache.oversized_bytes <= 24 << 20,
            "large pool exceeded 24 MiB: {}",
            cache.oversized_bytes
        );
        assert!(
            cache.slots.len() + cache.oversized.len() < 200,
            "growing text kept too many old versions: main={} large={}",
            cache.slots.len(),
            cache.oversized.len()
        );
    }
}
