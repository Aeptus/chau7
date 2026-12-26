package main

import (
	"errors"
	"sync/atomic"
	"testing"
	"testing/synctest"
	"time"
)

func TestBoundedCacheSharesLoadsAndExpires(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		cache := newBoundedCache[int](2, time.Minute)
		var loads atomic.Int32
		release := make(chan struct{})
		ready := make(chan struct{}, 10)
		done := make(chan struct{}, 10)
		load := func() (*int, error) {
			n := int(loads.Add(1))
			<-release
			return &n, nil
		}
		for range 10 {
			go func() {
				ready <- struct{}{}
				v, err := cache.get("same", load)
				done <- struct{}{}
				if err != nil || v == nil || *v != 1 {
					t.Errorf("wrong shared value %v %v", v, err)
				}
			}()
		}
		for range 10 {
			<-ready
		}
		close(release)
		for range 10 {
			<-done
		}
		if n := loads.Load(); n != 1 {
			t.Errorf("got %d simultaneous loads", n)
		}
		get := func(key string) int {
			v, err := cache.get(key, load)
			if err != nil {
				t.Fatal(err)
			}
			return *v
		}
		if get("second") != 2 || get("same") != 1 || get("third") != 3 || get("second") != 4 {
			t.Fatal("expected least recently used entry to be evicted")
		}
		if len(cache.entries) != 2 || cache.lru.Len() != 2 {
			t.Fatal("cache exceeded capacity")
		}
		time.Sleep(time.Minute)
		if get("second") != 5 {
			t.Fatal("expired hit")
		}
		cache.clear()
		if len(cache.entries) != 0 || cache.lru.Len() != 0 {
			t.Fatal("clear retained entries")
		}
	})
}

func TestBoundedCacheRetriesFailures(t *testing.T) {
	cache := newBoundedCache[int](1, time.Hour)
	failure := errors.New("unavailable")
	if _, err := cache.get("key", func() (*int, error) { return nil, failure }); err != failure {
		t.Fatal(err)
	}
	if v, err := cache.get("key", func() (*int, error) { return nil, nil }); v != nil || err != nil {
		t.Fatal("missing response cached")
	}
	if v, err := cache.get("key", func() (*int, error) { return new(int), nil }); v == nil || err != nil {
		t.Fatal("retry failed")
	}
}
