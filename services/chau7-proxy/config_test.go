package main

import (
	"errors"
	"testing"
	"time"
)

func testConfig(values map[string]string) (*Config, error) {
	return loadConfig(func(name string) string { return values[name] })
}

func TestProxyDefaults(t *testing.T) {
	if _, err := testConfig(nil); !errors.Is(err, ErrMissingDBPath) {
		t.Fatalf("missing database: %v", err)
	}
	cfg, err := testConfig(map[string]string{"CHAU7_DB_PATH": "test.db"})
	if err != nil {
		t.Fatal(err)
	}
	if cfg.Port != 18080 || cfg.TLSPort != 18081 || cfg.LogPrompts || !cfg.EnableBaseline ||
		cfg.LogLevel != "info" || cfg.IdleTimeout != 30*time.Minute || cfg.CandidateGracePeriod != 5*time.Second ||
		cfg.InjectionRepoOverridesDir != "" {
		t.Fatal("unexpected proxy defaults")
	}
}

func TestProxyOverrides(t *testing.T) {
	cfg, err := testConfig(map[string]string{
		"CHAU7_DB_PATH": "test.db", "CHAU7_PARENT_PID": "42",
		"CHAU7_PROXY_PORT": "65535", "CHAU7_TLS_PORT": "65534",
		"CHAU7_LOG_LEVEL": "warn", "CHAU7_LOG_PROMPTS": "1", "CHAU7_ENABLE_BASELINE": "0",
		"CHAU7_IDLE_TIMEOUT": "15", "CHAU7_CANDIDATE_GRACE_PERIOD": "9",
		"CHAU7_INJECTION_REPO_OVERRIDES": "/isolated-next-overlays",
	})
	if err != nil {
		t.Fatal(err)
	}
	if cfg.Port != 65535 || cfg.TLSPort != 65534 || cfg.ParentPID != 42 || !cfg.LogPrompts || cfg.EnableBaseline ||
		cfg.LogLevel != "warn" || cfg.IdleTimeout != 15*time.Minute || cfg.CandidateGracePeriod != 9*time.Second ||
		cfg.InjectionRepoOverridesDir != "/isolated-next-overlays" {
		t.Fatal("proxy overrides lost")
	}
}

func TestInvalidProxyOptions(t *testing.T) {
	for _, tc := range []struct{ name, value, field string }{
		{"CHAU7_PARENT_PID", "1", "CHAU7_PARENT_PID"},
		{"CHAU7_PROXY_PORT", "65535", "CHAU7_TLS_PORT"},
		{"CHAU7_PROXY_PORT", "0", "CHAU7_PROXY_PORT"},
		{"CHAU7_PROXY_PORT", "invalid", "CHAU7_PROXY_PORT"},
		{"CHAU7_TLS_PORT", "18080", "CHAU7_TLS_PORT"},
		{"CHAU7_TLS_PORT", "65536", "CHAU7_TLS_PORT"},
		{"CHAU7_LOG_LEVEL", "verbose", "CHAU7_LOG_LEVEL"},
		{"CHAU7_LOG_PROMPTS", "2", "CHAU7_LOG_PROMPTS"},
		{"CHAU7_ENABLE_BASELINE", "maybe", "CHAU7_ENABLE_BASELINE"},
		{"CHAU7_IDLE_TIMEOUT", "-1", "CHAU7_IDLE_TIMEOUT"},
		{"CHAU7_IDLE_TIMEOUT", "153722868", "CHAU7_IDLE_TIMEOUT"},
		{"CHAU7_CANDIDATE_GRACE_PERIOD", "9223372037", "CHAU7_CANDIDATE_GRACE_PERIOD"},
		{"CHAU7_CANDIDATE_GRACE_PERIOD", "bad", "CHAU7_CANDIDATE_GRACE_PERIOD"},
	} {
		t.Run(tc.name+"_"+tc.value, func(t *testing.T) {
			cfg, err := testConfig(map[string]string{"CHAU7_DB_PATH": "test.db", tc.name: tc.value})
			var fieldErr *ConfigError
			if cfg != nil || !errors.As(err, &fieldErr) || fieldErr.Field != tc.field {
				t.Fatalf("want failure for %s, got %v", tc.field, err)
			}
		})
	}
}
