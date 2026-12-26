package main

import (
	"container/list"
	"sync"
	"time"
)

const metadataCacheLimit = 256

// One owner per client and resource type. Only completed entries participate
// in LRU eviction. The map also counts in-flight reads against the limit.
type boundedCache[T any] struct {
	mu      sync.Mutex
	entries map[string]*cacheEntry[T]
	lru     list.List
	limit   int
	ttl     time.Duration
}

type cacheEntry[T any] struct {
	read    func() (*T, error)
	expires time.Time
	element *list.Element
}

func newBoundedCache[T any](limit int, ttl time.Duration) *boundedCache[T] {
	return &boundedCache[T]{entries: make(map[string]*cacheEntry[T]), limit: limit, ttl: ttl}
}

// Values are immutable inside the cache. Callers exposing mutable data must
// detach it before returning. A missing result or error is never retained.
func (c *boundedCache[T]) get(key string, load func() (*T, error)) (*T, error) {
	c.mu.Lock()
	if entry := c.entries[key]; entry != nil {
		if entry.element == nil {
			c.mu.Unlock()
			return entry.read()
		}
		if time.Now().Before(entry.expires) {
			c.lru.MoveToFront(entry.element)
			c.mu.Unlock()
			return entry.read()
		}
		c.lru.Remove(entry.element)
		delete(c.entries, key)
	}
	if len(c.entries) >= c.limit {
		oldest := c.lru.Back()
		if oldest == nil {
			// All slots are in flight. Avoid retaining additional keys.
			c.mu.Unlock()
			return load()
		}
		delete(c.entries, oldest.Value.(string))
		c.lru.Remove(oldest)
	}
	entry := &cacheEntry[T]{}
	entry.read = sync.OnceValues(func() (*T, error) {
		var retain bool
		defer func() {
			c.mu.Lock()
			defer c.mu.Unlock()
			// A clear can race a slow load. Never replace the newer generation.
			if c.entries[key] != entry {
				return
			}
			if !retain {
				delete(c.entries, key)
				return
			}
			entry.expires = time.Now().Add(c.ttl)
			entry.element = c.lru.PushFront(key)
		}()
		value, err := load()
		retain = err == nil && value != nil
		return value, err
	})
	c.entries[key] = entry
	c.mu.Unlock()
	return entry.read()
}

func (c *boundedCache[T]) clear() {
	c.mu.Lock()
	defer c.mu.Unlock()
	clear(c.entries)
	c.lru.Init()
}
