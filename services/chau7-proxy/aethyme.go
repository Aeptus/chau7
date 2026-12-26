package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"slices"
	"time"
)

// ContextPack represents metadata about an Aethyme context pack
type ContextPack struct {
	ID           string    `json:"id"`
	RepoID       string    `json:"repo_id"`
	Name         string    `json:"name"`
	Version      string    `json:"version"`
	TokenCount   int       `json:"token_count"`   // Compressed token count
	TokensSaved  int       `json:"tokens_saved"`  // Tokens saved by compression
	OriginalSize int       `json:"original_size"` // Original token count
	CreatedAt    time.Time `json:"created_at"`
	UpdatedAt    time.Time `json:"updated_at"`
}

// SkillPack represents metadata about an Aethyme skill pack
type SkillPack struct {
	ID          string   `json:"id"`
	RepoID      string   `json:"repo_id"`
	Name        string   `json:"name"`
	Description string   `json:"description"`
	Skills      []string `json:"skills"`
	Version     string   `json:"version"`
}

// RepoScorecard contains quality metrics for a repository
type RepoScorecard struct {
	RepoID           string    `json:"repo_id"`
	OverallScore     float64   `json:"overall_score"` // 0-100
	TestCoverage     float64   `json:"test_coverage"`
	DocCoverage      float64   `json:"doc_coverage"`
	CodeQuality      float64   `json:"code_quality"`
	ContextPackCount int       `json:"context_pack_count"`
	LastAnalyzed     time.Time `json:"last_analyzed"`
}

// AethymeClient provides access to the Aethyme API
type AethymeClient struct {
	baseURL    string
	apiKey     string
	httpClient *http.Client
	cache      *aethymeCache
}

type aethymeCache struct {
	contextPacks *boundedCache[ContextPack]
	skillPacks   *boundedCache[SkillPack]
	scorecards   *boundedCache[RepoScorecard]
}

const metadataTTL = 5 * time.Minute

// NewAethymeClient creates a new Aethyme API client
func NewAethymeClient(baseURL, apiKey string) (*AethymeClient, error) {
	if baseURL == "" {
		return nil, nil // Aethyme is optional
	}

	normalizedBaseURL, err := normalizeServiceBaseURL(baseURL)
	if err != nil {
		return nil, fmt.Errorf("invalid Aethyme base URL: %w", err)
	}

	return &AethymeClient{
		baseURL:    normalizedBaseURL,
		apiKey:     apiKey,
		httpClient: newRestrictedHTTPClient(10 * time.Second),
		cache: &aethymeCache{
			contextPacks: newBoundedCache[ContextPack](metadataCacheLimit, metadataTTL),
			skillPacks:   newBoundedCache[SkillPack](metadataCacheLimit, metadataTTL),
			scorecards:   newBoundedCache[RepoScorecard](metadataCacheLimit, metadataTTL),
		},
	}, nil
}

func readMetadata[T any](c *AethymeClient, cache *boundedCache[T], id, endpoint string) (*T, error) {
	item, err := cache.get(id, func() (*T, error) {
		url := buildServiceURL(c.baseURL, fmt.Sprintf(endpoint, id))
		resp, err := c.doRequest("GET", url)
		if err != nil {
			return nil, err
		}
		defer func() { _ = resp.Body.Close() }()
		if resp.StatusCode == http.StatusNotFound {
			return nil, nil
		}
		if resp.StatusCode != http.StatusOK {
			return nil, fmt.Errorf("aethyme: unexpected status %d", resp.StatusCode)
		}
		var result T
		if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
			return nil, fmt.Errorf("aethyme: failed to decode response: %w", err)
		}
		return &result, nil
	})
	if item == nil || err != nil {
		return nil, err
	}
	detached := *item
	return &detached, nil
}

// GetContextPack retrieves context pack metadata by ID.
func (c *AethymeClient) GetContextPack(packID string) (*ContextPack, error) {
	if c == nil || packID == "" {
		return nil, nil
	}
	return readMetadata(c, c.cache.contextPacks, packID, "/api/v1/context-packs/%s")
}

// GetSkillPack retrieves skill pack metadata by ID.
func (c *AethymeClient) GetSkillPack(packID string) (*SkillPack, error) {
	if c == nil || packID == "" {
		return nil, nil
	}
	pack, err := readMetadata(c, c.cache.skillPacks, packID, "/api/v1/skill-packs/%s")
	if pack != nil {
		pack.Skills = slices.Clone(pack.Skills)
	}
	return pack, err
}

// GetRepoScorecard retrieves a repository scorecard.
func (c *AethymeClient) GetRepoScorecard(repoID string) (*RepoScorecard, error) {
	if c == nil || repoID == "" {
		return nil, nil
	}
	return readMetadata(c, c.cache.scorecards, repoID, "/api/v1/repos/%s/scorecard")
}

// doRequest performs an HTTP request with authentication
func (c *AethymeClient) doRequest(method, url string) (*http.Response, error) {
	req, err := http.NewRequest(method, url, nil) // #nosec G704 -- URL is built from the normalized configured service base; newRestrictedHTTPClient checks DNS, dial addresses and redirects
	if err != nil {
		return nil, err
	}

	req.Header.Set("Accept", "application/json")
	if c.apiKey != "" {
		req.Header.Set("Authorization", "Bearer "+c.apiKey)
	}

	return c.httpClient.Do(req) // #nosec G704 -- restricted client rejects private/reserved resolved addresses and unsafe redirects
}

// Health checks if the Aethyme service is available
func (c *AethymeClient) Health() error {
	if c == nil {
		return nil // Aethyme is optional
	}

	url := buildServiceURL(c.baseURL, "/health")
	resp, err := c.httpClient.Get(url)
	if err != nil {
		return fmt.Errorf("aethyme: health check failed: %w", err)
	}
	defer func() { _ = resp.Body.Close() }()

	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("aethyme: health check returned %d", resp.StatusCode)
	}

	return nil
}

// ClearCache clears the local cache
func (c *AethymeClient) ClearCache() {
	if c == nil {
		return
	}

	c.cache.contextPacks.clear()
	c.cache.skillPacks.clear()
	c.cache.scorecards.clear()
}
