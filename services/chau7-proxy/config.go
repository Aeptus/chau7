package main

import (
	"math"
	"os"
	"path/filepath"
	"strconv"
	"time"
)

// Config holds the proxy server configuration loaded from environment variables.
// This design allows the same binary to be used by different host applications
// (Chau7, VS Code extension, CLI) by just setting the appropriate env vars.
type Config struct {
	ParentPID int

	// Port is the HTTP port to listen on (default: 18080)
	Port int

	// TLSPort is the HTTPS/WSS port for WebSocket-capable clients (default: Port+1).
	// A self-signed certificate is auto-generated on first start.
	TLSPort int

	// TLSCertPath and TLSKeyPath are paths to the self-signed cert and key.
	// If empty, defaults to <data_dir>/proxy-cert.pem and proxy-key.pem.
	TLSCertPath string
	TLSKeyPath  string

	// DBPath is the path to the SQLite database file
	DBPath string

	// IPCSocketPath is the path to the Unix socket for notifying the host app
	// If empty, IPC notifications are disabled
	IPCSocketPath string

	// LogPrompts controls whether to log prompt/response previews
	LogPrompts bool

	// LogLevel controls verbosity: "debug", "info", "warn", "error"
	LogLevel string

	// IdleTimeout is the duration of inactivity before suggesting a new task (default: 30 minutes)
	IdleTimeout time.Duration

	// CandidateGracePeriod is how long to wait before auto-confirming a task candidate (default: 5 seconds)
	CandidateGracePeriod time.Duration

	// v1.2 Features

	// AethymeURL is the base URL for the Aethyme API (optional)
	AethymeURL string

	// AethymeAPIKey is the API key for Aethyme authentication (optional)
	AethymeAPIKey string

	// MockupURL is the base URL for the Mockup SaaS analytics (optional)
	MockupURL string

	// MockupAPIKey is the API key for Mockup authentication (optional)
	MockupAPIKey string

	// EnableBaseline enables baseline estimation for token savings calculation
	EnableBaseline bool

	// InjectionRulesPath is the path to the prompt injection rules JSON file.
	// If empty, defaults to ~/.chau7/prompt-rules.json.
	InjectionRulesPath string

	// Optional Next-owned per-repository overrides; empty preserves Swift behavior.
	InjectionRepoOverridesDir string
}

// LoadConfig loads configuration from environment variables.
// Environment variables used:
//   - CHAU7_PARENT_PID: Expected host process (default: current parent)
//   - CHAU7_PROXY_PORT: HTTP port (default: 18080)
//   - CHAU7_DB_PATH: SQLite database path (required)
//   - CHAU7_IPC_SOCKET: Unix socket path for IPC (optional)
//   - CHAU7_LOG_PROMPTS: "1" to enable prompt logging (default: "0")
//   - CHAU7_LOG_LEVEL: Log level (default: "info")
//   - CHAU7_IDLE_TIMEOUT: Idle gap for new task in minutes (default: 30)
//   - CHAU7_CANDIDATE_GRACE_PERIOD: Seconds before candidate auto-confirms (default: 5)
//   - CHAU7_AETHYME_URL: Aethyme API base URL (optional, v1.2)
//   - CHAU7_AETHYME_API_KEY: Aethyme API key (optional, v1.2)
//   - CHAU7_MOCKUP_URL: Mockup SaaS base URL (optional, v1.2)
//   - CHAU7_MOCKUP_API_KEY: Mockup API key (optional, v1.2)
//   - CHAU7_ENABLE_BASELINE: "1" to enable baseline estimation (default: "1", v1.2)
//   - CHAU7_INJECTION_REPO_OVERRIDES: Optional Next-owned rule overlay directory
//   - CHAU7_TLS_PORT: HTTPS/WSS port (default: CHAU7_PROXY_PORT+1)
//   - CHAU7_TLS_CERT: Path to TLS certificate PEM (default: <db_dir>/proxy-cert.pem)
//   - CHAU7_TLS_KEY: Path to TLS private key PEM (default: <db_dir>/proxy-key.pem)
func LoadConfig() (*Config, error) {
	return loadConfig(os.Getenv)
}

func loadConfig(get func(string) string) (*Config, error) {
	cfg := &Config{
		ParentPID:     os.Getppid(),
		LogLevel:      get("CHAU7_LOG_LEVEL"),
		DBPath:        get("CHAU7_DB_PATH"),
		IPCSocketPath: get("CHAU7_IPC_SOCKET"),
		AethymeURL:    get("CHAU7_AETHYME_URL"),
		AethymeAPIKey: get("CHAU7_AETHYME_API_KEY"),
		MockupURL:     get("CHAU7_MOCKUP_URL"),
		MockupAPIKey:  get("CHAU7_MOCKUP_API_KEY"),
	}

	if cfg.DBPath == "" {
		return nil, ErrMissingDBPath
	}
	if raw := get("CHAU7_PARENT_PID"); raw != "" {
		pid, err := strconv.ParseInt(raw, 10, 32)
		if err != nil || pid <= 1 {
			return nil, &ConfigError{"CHAU7_PARENT_PID", "expected a process ID greater than 1"}
		}
		cfg.ParentPID = int(pid)
	}
	var err error
	if cfg.Port, err = portOption(get, "CHAU7_PROXY_PORT", 18080); err != nil {
		return nil, err
	}
	if cfg.TLSPort, err = portOption(get, "CHAU7_TLS_PORT", cfg.Port+1); err != nil {
		return nil, err
	}
	if cfg.Port == cfg.TLSPort {
		return nil, &ConfigError{"CHAU7_TLS_PORT", "must differ from CHAU7_PROXY_PORT"}
	}

	// TLS cert/key paths default to alongside the database
	if certPath := get("CHAU7_TLS_CERT"); certPath != "" {
		cfg.TLSCertPath = certPath
	} else {
		cfg.TLSCertPath = filepath.Join(filepath.Dir(cfg.DBPath), "proxy-cert.pem")
	}
	if keyPath := get("CHAU7_TLS_KEY"); keyPath != "" {
		cfg.TLSKeyPath = keyPath
	} else {
		cfg.TLSKeyPath = filepath.Join(filepath.Dir(cfg.DBPath), "proxy-key.pem")
	}

	switch cfg.LogLevel {
	case "":
		cfg.LogLevel = "info"
	case "debug", "info", "warn", "error":
	default:
		return nil, &ConfigError{"CHAU7_LOG_LEVEL", "expected debug, info, warn or error"}
	}
	if cfg.LogPrompts, err = flagOption(get, "CHAU7_LOG_PROMPTS", false); err != nil {
		return nil, err
	}
	if cfg.EnableBaseline, err = flagOption(get, "CHAU7_ENABLE_BASELINE", true); err != nil {
		return nil, err
	}
	if cfg.IdleTimeout, err = durationOption(get, "CHAU7_IDLE_TIMEOUT", 30, time.Minute); err != nil {
		return nil, err
	}
	if cfg.CandidateGracePeriod, err = durationOption(get, "CHAU7_CANDIDATE_GRACE_PERIOD", 5, time.Second); err != nil {
		return nil, err
	}

	cfg.InjectionRulesPath = get("CHAU7_INJECTION_RULES")
	cfg.InjectionRepoOverridesDir = get("CHAU7_INJECTION_REPO_OVERRIDES")

	return cfg, nil
}

func portOption(get func(string) string, name string, fallback int) (int, error) {
	port := fallback
	var err error
	if raw := get(name); raw != "" {
		port, err = strconv.Atoi(raw)
	}
	if err != nil || port < 1 || port > 65535 {
		return 0, &ConfigError{name, "expected a port from 1 to 65535"}
	}
	return port, nil
}

func flagOption(get func(string) string, name string, fallback bool) (bool, error) {
	switch get(name) {
	case "":
		return fallback, nil
	case "1":
		return true, nil
	case "0":
		return false, nil
	default:
		return false, &ConfigError{name, "expected 0 or 1"}
	}
}

func durationOption(get func(string) string, name string, fallback int64, unit time.Duration) (time.Duration, error) {
	count := fallback
	var err error
	if raw := get(name); raw != "" {
		count, err = strconv.ParseInt(raw, 10, 64)
	}
	if err != nil || count <= 0 || count > math.MaxInt64/int64(unit) {
		return 0, &ConfigError{name, "expected a positive whole number within duration range"}
	}
	return time.Duration(count) * unit, nil
}

// Custom errors for configuration validation
var (
	ErrMissingDBPath = &ConfigError{Field: "CHAU7_DB_PATH", Message: "database path is required"}
)

type ConfigError struct {
	Field   string
	Message string
}

func (e *ConfigError) Error() string {
	return e.Field + ": " + e.Message
}
