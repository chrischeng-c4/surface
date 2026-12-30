//! Bounded O(1) cache with dual entry/byte limits, 2-random recency eviction,
//! and a byte-budgeted aging-MRU large-entry pool.
//!
//! Lookup hashes a borrowed query without allocating and checks the main hash
//! table before the disjoint large pool. The main pool picks two random slots
//! and drops the older `last_used`, which stays O(1) and avoids full-cache LRU
//! thrashing when a window holds more texts than the limit. Entries larger than
//! `max_entry_bytes` live in a separate byte-budgeted large pool so long texts
//! cannot push out normal UI labels. The large pool tracks its own per-pool
//! `oversized_tick` (unaffected by main-pool traffic): stale entries idle for
//! more than `2 * pool_len` large-pool accesses are evicted oldest-first (LRU)
//! so working-set shifts converge to full hits, while active cyclic scans
//! protect the most recently used entry and evict the second newest to avoid
//! strict-LRU 100%-miss cliffs. At most one entry larger than
//! `oversized_max_bytes` may remain while active and is dropped after
//! `max_idle_lookups` without use.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::mem::size_of;

/// Prehashed-`u64` index hasher for `HashMap<u64, usize, BuildMixedU64Hasher>`.
/// Callers already compute a 64-bit hash with `FastHasher` (and verify full
/// key equality via `CacheKey::matches`), so this applies a fast 3-op bit mix
/// instead of re-hashing the `u64` through SipHash on every lookup.
#[derive(Default)]
struct MixedU64Hasher(u64);

impl Hasher for MixedU64Hasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(b);
        }
    }

    #[inline]
    fn write_u64(&mut self, mut i: u64) {
        // Fast SplitMix-style avalanche so hashbrown's top-7-bit `h2` tag and
        // low-bit bucket index are both well distributed without SipHash cost.
        i ^= i >> 30;
        i = i.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        i ^= i >> 27;
        self.0 = i;
    }
}

#[derive(Clone, Copy, Default)]
struct BuildMixedU64Hasher;

impl BuildHasher for BuildMixedU64Hasher {
    type Hasher = MixedU64Hasher;

    #[inline]
    fn build_hasher(&self) -> MixedU64Hasher {
        MixedU64Hasher::default()
    }
}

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
    index: HashMap<u64, usize, BuildMixedU64Hasher>,
    bytes: usize,
    oversized: Vec<Slot<K, V>>,
    oversized_used: Vec<u64>,
    oversized_tick: u64,
    oversized_bytes: usize,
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
            index: HashMap::with_hasher(BuildMixedU64Hasher),
            bytes: 0,
            oversized: Vec::new(),
            oversized_used: Vec::new(),
            oversized_tick: 0,
            oversized_bytes: 0,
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
        self.oversized_used.clear();
        self.oversized_tick = 0;
        self.oversized_bytes = 0;
    }

    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn len(&self) -> usize {
        self.slots.len() + self.oversized.len()
    }

    /// True when the large pool currently holds a single entry larger than
    /// `oversized_max_bytes`.
    #[inline]
    pub(crate) fn has_over_budget(&self) -> bool {
        self.oversized_bytes > self.oversized_max_bytes
    }

    /// True when the large pool currently holds bytes above `threshold`.
    #[inline]
    pub(crate) fn has_large_above(&self, threshold: usize) -> bool {
        self.oversized_bytes > threshold
    }

    /// Bytes currently held in the large pool.
    #[inline]
    pub(crate) fn oversized_bytes(&self) -> usize {
        self.oversized_bytes
    }

    /// Evict one entry from the large pool using aging-MRU: if the oldest entry
    /// is stale (idle for more than `2 * pool_len` large-pool accesses), evict
    /// it (LRU) so a new working set converges to hits. Otherwise (active
    /// cyclic scan), protect the most recently used entry and evict the second
    /// newest to avoid strict-LRU 100%-miss cliffs.
    pub(crate) fn evict_one_oversized(&mut self) -> bool {
        let n = self.oversized.len();
        if n == 0 {
            return false;
        }
        let otick = self.oversized_tick;
        let victim = if n == 1 {
            0
        } else {
            let oldest = self
                .oversized_used
                .iter()
                .enumerate()
                .min_by_key(|(i, used)| (**used, *i))
                .map(|(i, _)| i)
                .expect("oversized is non-empty");
            if otick.wrapping_sub(self.oversized_used[oldest]) > (2 * n) as u64 {
                oldest
            } else {
                let newest = self
                    .oversized_used
                    .iter()
                    .enumerate()
                    .max_by_key(|(i, used)| (**used, *i))
                    .map(|(i, _)| i)
                    .expect("oversized has at least 2 entries");
                self.oversized_used
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != newest)
                    .max_by_key(|(i, used)| (**used, *i))
                    .map(|(i, _)| i)
                    .expect("oversized has a second entry")
            }
        };
        let removed = self.oversized.swap_remove(victim);
        self.oversized_used.swap_remove(victim);
        self.oversized_bytes -= removed.bytes;
        true
    }

    /// Drop an over-budget huge entry when it has not been used for at least
    /// `max_idle_lookups` lookups.
    pub(crate) fn expire_over_budget(&mut self, now: u64, max_idle_lookups: u64) -> bool {
        self.expire_large_above(now, max_idle_lookups, self.oversized_max_bytes)
    }

    /// Drop large-pool entries when total large-pool bytes exceed `threshold`
    /// and every entry in the pool has been idle for at least `max_idle_lookups`.
    pub(crate) fn expire_large_above(
        &mut self,
        now: u64,
        max_idle_lookups: u64,
        threshold: usize,
    ) -> bool {
        if self.oversized_bytes <= threshold {
            return false;
        }
        let idle = self
            .oversized
            .iter()
            .all(|slot| now.wrapping_sub(slot.last_used) >= max_idle_lookups);
        if idle {
            self.oversized.clear();
            self.oversized_used.clear();
            self.oversized_bytes = 0;
            return true;
        }
        false
    }

    /// Total tracked bytes held in the main table and large pool,
    /// including `HashMap` bucket overhead.
    #[cfg(all(test, feature = "bundled-fonts"))]
    pub(crate) fn held_bytes(&self) -> usize {
        let table = self.index.capacity() * 8 / 7 * (size_of::<(u64, usize)>() + 1);
        let spare_slots = (self.slots.capacity() - self.slots.len()) * size_of::<Slot<K, V>>();
        self.bytes + self.oversized_bytes + table + spare_slots
    }

    fn next_rand(&mut self) -> usize {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x as usize
    }

    pub(crate) fn get_entry_mut<Q: ?Sized>(
        &mut self,
        hash: u64,
        query: &Q,
        now: u64,
    ) -> Option<(&K, &mut V)>
    where
        K: CacheKey<Q>,
    {
        if let Some(&idx) = self.index.get(&hash) {
            if self.slots[idx].key.matches(query) {
                let slot = &mut self.slots[idx];
                slot.last_used = now;
                return Some((&slot.key, &mut slot.value));
            }
        }
        if !self.oversized.is_empty() {
            if let Some(pos) = self
                .oversized
                .iter()
                .position(|slot| slot.hash == hash && slot.key.matches(query))
            {
                self.oversized_tick = self.oversized_tick.wrapping_add(1);
                self.oversized_used[pos] = self.oversized_tick;
                let slot = &mut self.oversized[pos];
                slot.last_used = now;
                return Some((&slot.key, &mut slot.value));
            }
        }
        None
    }

    pub(crate) fn get_mut<Q: ?Sized>(&mut self, hash: u64, query: &Q, now: u64) -> Option<&mut V>
    where
        K: CacheKey<Q>,
    {
        self.get_entry_mut(hash, query, now).map(|(_, v)| v)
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
            self.oversized_used.swap_remove(pos);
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
        now: u64,
    ) -> &mut V
    where
        K: CacheKey<Q>,
    {
        let entry_bytes = size_of::<Slot<K, V>>() + key.key_bytes() + value_bytes;
        if let Some(&existing) = self.index.get(&hash) {
            self.remove_slot(existing);
        }
        self.remove_oversized_by_hash(hash);

        if entry_bytes > self.max_entry_bytes {
            self.oversized_tick = self.oversized_tick.wrapping_add(1);
            let otick = self.oversized_tick;
            while !self.oversized.is_empty()
                && self.oversized_bytes + entry_bytes > self.oversized_max_bytes
            {
                self.evict_one_oversized();
            }
            self.oversized_bytes += entry_bytes;
            self.oversized_used.push(otick);
            self.oversized.push(Slot {
                hash,
                key,
                value,
                last_used: now,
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
            last_used: now,
            bytes: entry_bytes,
        });
        self.index.insert(hash, idx);
        &mut self.slots[idx].value
    }
}

/// Evict entries from `secondary`'s large pool until the combined large-pool
/// bytes of `primary` and `secondary` fit within `shared_budget`. If `primary`
/// alone exceeds `shared_budget` (one active huge entry), `secondary` is
/// drained to zero and `primary` relies on `expire_over_budget`.
pub(crate) fn enforce_shared_large_budget<K1, V1, K2, V2>(
    primary: &mut BoundedCache<K1, V1>,
    secondary: &mut BoundedCache<K2, V2>,
    shared_budget: usize,
) {
    while primary.oversized_bytes() + secondary.oversized_bytes() > shared_budget {
        if !secondary.evict_one_oversized() {
            break;
        }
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
        cache.insert(42, StrKey("alpha".into()), 1, 16, 1);
        assert_eq!(cache.get_mut(42, "alpha", 2), Some(&mut 1));
        assert_eq!(cache.get_mut(42, "beta", 3), None);

        cache.insert(42, StrKey("beta".into()), 2, 16, 4);
        assert_eq!(cache.get_mut(42, "alpha", 5), None);
        assert_eq!(cache.get_mut(42, "beta", 6), Some(&mut 2));
        assert_eq!(cache.slots.len(), 1);
        assert_eq!(cache.index.len(), 1);
    }

    #[test]
    fn large_pool_uses_lru_byte_budget_and_expires_over_budget_huge_entry() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(16, 4096, 200, 1200);
        for i in 0..5 {
            let k = format!("k{i}");
            cache.insert(i as u64 + 1, StrKey(k), i as u32, 16, i as u64 + 1);
        }
        assert_eq!(cache.slots.len(), 5);

        // Four large entries (~260 B each, total ~1040 B <= 1200 B) all fit together
        // (no 2-slot cap).
        cache.insert(100, StrKey("big1".into()), 100, 210, 10);
        cache.insert(101, StrKey("big2".into()), 101, 210, 11);
        cache.insert(102, StrKey("big3".into()), 102, 210, 12);
        cache.insert(103, StrKey("big4".into()), 103, 210, 13);
        assert_eq!(cache.slots.len(), 5, "normal entries must not be evicted");
        assert_eq!(cache.oversized.len(), 4);

        // Touch big1 so it is the most recently used; inserting big5 protects
        // big1 and evicts big4 (the next-most-recently-used entry).
        let _ = cache.get_mut(100, "big1", 14);
        cache.insert(104, StrKey("big5".into()), 104, 210, 15);
        assert_eq!(cache.oversized.len(), 4);
        assert_eq!(cache.get_mut(103, "big4", 16), None);
        assert_eq!(cache.get_mut(100, "big1", 17), Some(&mut 100));
        assert_eq!(cache.get_mut(104, "big5", 18), Some(&mut 104));
        assert!(!cache.has_over_budget());

        // One single entry larger than oversized_max_bytes fits alone without touching
        // the main table.
        cache.insert(200, StrKey("huge".into()), 200, 2000, 20);
        assert_eq!(cache.oversized.len(), 1);
        assert!(cache.has_over_budget());
        assert_eq!(cache.get_mut(200, "huge", 100), Some(&mut 200));
        assert_eq!(cache.slots.len(), 5, "normal entries remain untouched");

        // Still active at +999 lookups (< 1000).
        assert!(!cache.expire_over_budget(1099, 1000));
        assert_eq!(cache.oversized.len(), 1);

        // Dropped once idle for >= 1000 lookups.
        assert!(cache.expire_over_budget(1100, 1000));
        assert_eq!(cache.oversized.len(), 0);
        assert_eq!(cache.oversized_bytes, 0);
        assert!(!cache.has_over_budget());
    }

    #[test]
    fn swap_remove_keeps_index_and_byte_invariants_across_evictions() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(4, 4096, 1024, 2048);
        for i in 0..50u64 {
            let k = format!("key-{i}");
            cache.insert(i, StrKey(k), i as u32, 32, i + 1);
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
        cache.insert(1, StrKey("old".into()), 1, 16, 1);
        cache.insert(2, StrKey("new".into()), 2, 16, 2);
        cache.insert(3, StrKey("newest".into()), 3, 16, 3);
        assert_eq!(
            cache.get_mut(1, "old", 4),
            None,
            "oldest entry must be evicted"
        );
        assert_eq!(
            cache.get_mut(2, "new", 5),
            Some(&mut 2),
            "newer entry must survive eviction"
        );
        assert_eq!(cache.get_mut(3, "newest", 6), Some(&mut 3));

        // Touching "new" makes it newer than "newest"; inserting "fourth" drops "newest".
        let _ = cache.get_mut(2, "new", 7);
        cache.insert(4, StrKey("fourth".into()), 4, 16, 8);
        assert_eq!(cache.get_mut(3, "newest", 9), None);
        assert_eq!(cache.get_mut(2, "new", 10), Some(&mut 2));
        assert_eq!(cache.get_mut(4, "fourth", 11), Some(&mut 4));
    }

    #[test]
    fn main_table_enforces_byte_limit() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(1000, 1024, 512, 2048);
        for i in 0..20u64 {
            let k = format!("entry-{i}");
            cache.insert(i + 1, StrKey(k), i as u32, 200, i + 1);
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
            cache.insert(i as u64, StrKey(s.clone()), i as u32, i * 128, i as u64);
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

    #[test]
    fn large_pool_cyclic_scan_over_budget_avoids_full_thrash() {
        // Each entry is 210 B value + key + Slot (~260-280 B). A 2,600 B large pool
        // holds 9 entries cleanly.
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(16, 4096, 200, 2600);
        let mut tick = 0u64;
        for (n, max_avg_misses) in [(10usize, 2.0f64), (12usize, 5.0f64)] {
            cache.clear();
            let keys: Vec<String> = (0..n).map(|i| format!("seg-{i:02}")).collect();
            // Warmup 2 full frames
            for _ in 0..2 {
                for (i, k) in keys.iter().enumerate() {
                    tick += 1;
                    if cache.get_mut(i as u64 + 1, k.as_str(), tick).is_none() {
                        cache.insert(i as u64 + 1, StrKey(k.clone()), i as u32, 210, tick);
                    }
                }
            }
            let frames = 10usize;
            let mut total_misses = 0usize;
            for _ in 0..frames {
                for (i, k) in keys.iter().enumerate() {
                    tick += 1;
                    if cache.get_mut(i as u64 + 1, k.as_str(), tick).is_none() {
                        total_misses += 1;
                        cache.insert(i as u64 + 1, StrKey(k.clone()), i as u32, 210, tick);
                    }
                }
            }
            let avg_misses = total_misses as f64 / frames as f64;
            assert!(
                avg_misses <= max_avg_misses,
                "cyclic scan of {n} large entries thrashed: avg_misses={avg_misses:.2} > {max_avg_misses}"
            );
        }
    }

    #[test]
    fn large_pool_protects_most_recently_used_entry_on_eviction() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(16, 4096, 200, 1200);
        cache.insert(100, StrKey("big1".into()), 100, 210, 10);
        cache.insert(101, StrKey("big2".into()), 101, 210, 11);
        cache.insert(102, StrKey("big3".into()), 102, 210, 12);
        cache.insert(103, StrKey("big4".into()), 103, 210, 13);
        // Touch big1 so it is the single most recently used entry; inserting big5
        // must keep big1 and evict big4 (second newest), not big2 (oldest).
        let _ = cache.get_mut(100, "big1", 14);
        cache.insert(104, StrKey("big5".into()), 104, 210, 15);
        assert_eq!(cache.oversized.len(), 4);
        assert_eq!(cache.get_mut(100, "big1", 16), Some(&mut 100));
        assert_eq!(cache.get_mut(104, "big5", 17), Some(&mut 104));
        assert_eq!(cache.get_mut(101, "big2", 18), Some(&mut 101));
        assert_eq!(cache.get_mut(103, "big4", 19), None);
    }

    #[test]
    fn large_pool_working_set_shift_converges_to_hits() {
        // 2,600 B large pool holds 9 entries (~270 B each including Slot + key).
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(64, 8192, 200, 2600);
        let mut tick = 0u64;
        for active_count in [3usize, 8usize] {
            cache.clear();
            // Fill pool with 9 unrelated stale large entries.
            for frame in 0..2 {
                for i in 0..9usize {
                    let k = format!("old-{i:02}");
                    tick += 1;
                    let h = 100 + i as u64;
                    if cache.get_mut(h, k.as_str(), tick).is_none() {
                        cache.insert(h, StrKey(k), i as u32, 210, tick);
                    }
                    let _ = frame;
                }
            }
            // Switch to `active_count` brand-new entries that fit inside the pool,
            // with unrelated small main-pool traffic interleaved between accesses.
            for _ in 0..8 {
                for j in 0..active_count {
                    for s in 0..50usize {
                        let sk = format!("ui-{s:02}");
                        tick += 1;
                        let sh = 10_000 + s as u64;
                        if cache.get_mut(sh, sk.as_str(), tick).is_none() {
                            cache.insert(sh, StrKey(sk), s as u32, 16, tick);
                        }
                    }
                    let k = format!("new-{j:02}");
                    tick += 1;
                    let h = 1_000 + j as u64;
                    if cache.get_mut(h, k.as_str(), tick).is_none() {
                        cache.insert(h, StrKey(k), j as u32, 210, tick);
                    }
                }
            }
            // After warmup, every active entry must hit cleanly with 0 misses.
            let mut misses = 0usize;
            for _ in 0..3 {
                for j in 0..active_count {
                    let k = format!("new-{j:02}");
                    tick += 1;
                    let h = 1_000 + j as u64;
                    if cache.get_mut(h, k.as_str(), tick).is_none() {
                        misses += 1;
                        cache.insert(h, StrKey(k), j as u32, 210, tick);
                    }
                }
            }
            assert_eq!(
                misses, 0,
                "working-set shift (9 stale -> {active_count} active) failed to converge: {misses} misses"
            );
        }

        // Mixed-size shift: fill with 4 stale 600 B entries, switch to 3x500 B + 2x250 B
        // fitting within 2,400 B.
        let mut mixed: BoundedCache<StrKey, u32> = BoundedCache::new(16, 4096, 150, 2400);
        tick = 0;
        for _ in 0..2 {
            for i in 0..4usize {
                let k = format!("mix-old-{i}");
                tick += 1;
                if mixed.get_mut(100 + i as u64, k.as_str(), tick).is_none() {
                    mixed.insert(100 + i as u64, StrKey(k), i as u32, 520, tick);
                }
            }
        }
        for _ in 0..8 {
            for i in 0..5usize {
                let k = format!("mix-new-{i}");
                let val_bytes = if i < 3 { 440 } else { 190 };
                tick += 1;
                if mixed.get_mut(200 + i as u64, k.as_str(), tick).is_none() {
                    mixed.insert(200 + i as u64, StrKey(k), i as u32, val_bytes, tick);
                }
            }
        }
        let mut mixed_misses = 0usize;
        for _ in 0..2 {
            for i in 0..5usize {
                let k = format!("mix-new-{i}");
                tick += 1;
                if mixed.get_mut(200 + i as u64, k.as_str(), tick).is_none() {
                    mixed_misses += 1;
                }
            }
        }
        assert_eq!(
            mixed_misses, 0,
            "mixed-size shift failed to converge: {mixed_misses} misses"
        );
    }

    #[test]
    fn index_handles_edge_u64_hashes_and_shared_budget_drains_secondary_first() {
        let mut cache: BoundedCache<StrKey, u32> = BoundedCache::new(8, 4096, 1024, 2048);
        for (idx, h) in [
            0u64,
            1,
            u64::MAX,
            0x8000_0000_0000_0000,
            0xDEAD_BEEF_CAFE_BABE,
        ]
        .into_iter()
        .enumerate()
        {
            let k = format!("edge-{idx}");
            cache.insert(h, StrKey(k.clone()), idx as u32, 16, idx as u64 + 1);
            assert_eq!(
                cache.get_mut(h, k.as_str(), idx as u64 + 10),
                Some(&mut (idx as u32))
            );
            // Same hash with a different key must never return a wrong entry.
            assert_eq!(cache.get_mut(h, "wrong-key", idx as u64 + 20), None);
        }

        let mut primary: BoundedCache<StrKey, u32> = BoundedCache::new(8, 4096, 100, 2000);
        let mut secondary: BoundedCache<StrKey, u32> = BoundedCache::new(8, 4096, 100, 2000);
        for i in 0..3u64 {
            primary.insert(10 + i, StrKey(format!("p{i}")), i as u32, 300, i + 1);
            secondary.insert(20 + i, StrKey(format!("s{i}")), i as u32, 300, i + 1);
        }
        let shared_cap = 1500;
        super::enforce_shared_large_budget(&mut primary, &mut secondary, shared_cap);
        assert!(
            primary.oversized_bytes() + secondary.oversized_bytes() <= shared_cap,
            "shared budget exceeded"
        );
        assert_eq!(
            primary.oversized.len(),
            3,
            "primary entries must be preserved while secondary can evict"
        );
        assert!(secondary.oversized.len() < 3);
    }
}
