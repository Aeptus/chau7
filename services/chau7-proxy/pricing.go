package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
)

// PricingTableVersion records when the built-in pricing table was last updated.
// If you see fallback warnings in logs, consider updating this table or adding
// overrides to ~/.chau7/pricing.json.
const PricingTableVersion = "2026-10-03-accounting-v2"

// ModelPricing contains the pricing information for a model
type ModelPricing struct {
	InputPerMillion           float64 // USD per 1M input tokens
	OutputPerMillion          float64 // USD per 1M output tokens
	CacheCreationPerMillion   float64 // USD per 1M cache write tokens (0 = use 1.25x input)
	CacheReadPerMillion       float64 // USD per 1M cache read tokens (0 = use 0.1x input)
	ReasoningOutputPerMillion float64 // USD per 1M reasoning output tokens (0 = use output rate)
}

// CalculateCost computes the cost in USD for a given number of tokens
func (p ModelPricing) CalculateCost(inputTokens, outputTokens int) float64 {
	inputCost := (float64(inputTokens) / 1_000_000.0) * p.InputPerMillion
	outputCost := (float64(outputTokens) / 1_000_000.0) * p.OutputPerMillion
	return inputCost + outputCost
}

// CalculateFullCost computes cost including cache and reasoning tokens.
//
// IMPORTANT: OpenAI's completion_tokens already includes reasoning tokens as a
// subset. To avoid double-billing, we subtract reasoning from output before
// computing output cost, then bill reasoning separately (at the same rate for
// most models, but this allows future differentiation).
func (p ModelPricing) CalculateFullCost(input, output, cacheCreation, cacheRead, reasoning int) float64 {
	cost := (float64(input) / 1e6) * p.InputPerMillion

	// Subtract reasoning from output to avoid double-counting when the provider
	// includes reasoning in completion_tokens (OpenAI). For providers that don't
	// report reasoning (reasoning=0), this is a no-op.
	nonReasoningOutput := output - reasoning
	if nonReasoningOutput < 0 {
		nonReasoningOutput = 0
	}
	cost += (float64(nonReasoningOutput) / 1e6) * p.OutputPerMillion

	// Cache creation: 1.25x input rate for Anthropic (default), or explicit rate
	if cacheCreation > 0 {
		rate := p.CacheCreationPerMillion
		if rate == 0 {
			rate = p.InputPerMillion * 1.25
		}
		cost += (float64(cacheCreation) / 1e6) * rate
	}

	// Cache read: 0.1x input rate for Anthropic, 0.5x for OpenAI (default to 0.1x)
	if cacheRead > 0 {
		rate := p.CacheReadPerMillion
		if rate == 0 {
			rate = p.InputPerMillion * 0.1
		}
		cost += (float64(cacheRead) / 1e6) * rate
	}

	// Reasoning tokens billed at output rate unless explicitly set
	if reasoning > 0 {
		rate := p.ReasoningOutputPerMillion
		if rate == 0 {
			rate = p.OutputPerMillion
		}
		cost += (float64(reasoning) / 1e6) * rate
	}

	return cost
}

// PricingTable contains pricing for known models (updated PricingTableVersion).
// Prices are in USD per 1 million tokens.
// Override any entry via ~/.chau7/pricing.json (see LoadCustomPricing).
var PricingTable = map[string]ModelPricing{
	// ── Anthropic ───────────────────────────────────────────────────────
	"claude-opus-4-6":            {InputPerMillion: 5.00, OutputPerMillion: 25.00},
	"claude-sonnet-4-6":          {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-haiku-4-5":           {InputPerMillion: 1.00, OutputPerMillion: 5.00},
	"claude-opus-4-5":            {InputPerMillion: 5.00, OutputPerMillion: 25.00},
	"claude-sonnet-4-5":          {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-opus-4-1":            {InputPerMillion: 15.00, OutputPerMillion: 75.00},
	"claude-opus-4":              {InputPerMillion: 15.00, OutputPerMillion: 75.00},
	"claude-opus-4-20250514":     {InputPerMillion: 15.00, OutputPerMillion: 75.00},
	"claude-sonnet-4":            {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-sonnet-4-20250514":   {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-3-5-sonnet":          {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-3-5-sonnet-20241022": {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-3-5-haiku":           {InputPerMillion: 0.80, OutputPerMillion: 4.00},
	"claude-3-5-haiku-20241022":  {InputPerMillion: 0.80, OutputPerMillion: 4.00},
	"claude-3-opus":              {InputPerMillion: 15.00, OutputPerMillion: 75.00},
	"claude-3-opus-20240229":     {InputPerMillion: 15.00, OutputPerMillion: 75.00},
	"claude-3-sonnet":            {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-3-sonnet-20240229":   {InputPerMillion: 3.00, OutputPerMillion: 15.00},
	"claude-3-haiku":             {InputPerMillion: 0.25, OutputPerMillion: 1.25},
	"claude-3-haiku-20240307":    {InputPerMillion: 0.25, OutputPerMillion: 1.25},

	// ── OpenAI ─────────────────────────────────────────────────────────
	// CacheReadPerMillion = 0.5x input (OpenAI's cached pricing)
	"gpt-5.4":                {InputPerMillion: 2.50, OutputPerMillion: 15.00, CacheReadPerMillion: 0.25},
	"gpt-5.4-mini":           {InputPerMillion: 0.75, OutputPerMillion: 4.50, CacheReadPerMillion: 0.075},
	"gpt-5.4-nano":           {InputPerMillion: 0.20, OutputPerMillion: 1.25, CacheReadPerMillion: 0.02},
	"gpt-5.3-codex":          {InputPerMillion: 1.75, OutputPerMillion: 14.00, CacheReadPerMillion: 0.175},
	"gpt-5.3-chat":           {InputPerMillion: 1.75, OutputPerMillion: 14.00, CacheReadPerMillion: 0.175},
	"gpt-5.2":                {InputPerMillion: 1.75, OutputPerMillion: 14.00, CacheReadPerMillion: 0.175},
	"gpt-5.1":                {InputPerMillion: 1.25, OutputPerMillion: 10.00, CacheReadPerMillion: 0.125},
	"gpt-5":                  {InputPerMillion: 1.25, OutputPerMillion: 10.00, CacheReadPerMillion: 0.125},
	"gpt-5-mini":             {InputPerMillion: 0.25, OutputPerMillion: 2.00, CacheReadPerMillion: 0.025},
	"gpt-4.1":                {InputPerMillion: 2.00, OutputPerMillion: 8.00, CacheReadPerMillion: 0.50},
	"gpt-4.1-mini":           {InputPerMillion: 0.40, OutputPerMillion: 1.60, CacheReadPerMillion: 0.10},
	"gpt-4.1-nano":           {InputPerMillion: 0.10, OutputPerMillion: 0.40, CacheReadPerMillion: 0.025},
	"gpt-4o":                 {InputPerMillion: 2.50, OutputPerMillion: 10.00, CacheReadPerMillion: 1.25},
	"gpt-4o-2024-11-20":      {InputPerMillion: 2.50, OutputPerMillion: 10.00, CacheReadPerMillion: 1.25},
	"gpt-4o-mini":            {InputPerMillion: 0.15, OutputPerMillion: 0.60, CacheReadPerMillion: 0.075},
	"gpt-4o-mini-2024-07-18": {InputPerMillion: 0.15, OutputPerMillion: 0.60, CacheReadPerMillion: 0.075},
	"gpt-4-turbo":            {InputPerMillion: 10.00, OutputPerMillion: 30.00},
	"gpt-4-turbo-preview":    {InputPerMillion: 10.00, OutputPerMillion: 30.00},
	"gpt-4":                  {InputPerMillion: 30.00, OutputPerMillion: 60.00},
	"gpt-3.5-turbo":          {InputPerMillion: 0.50, OutputPerMillion: 1.50},
	"o3":                     {InputPerMillion: 2.00, OutputPerMillion: 8.00, CacheReadPerMillion: 0.50},
	"o4-mini":                {InputPerMillion: 1.10, OutputPerMillion: 4.40, CacheReadPerMillion: 0.275},
	"o3-mini":                {InputPerMillion: 1.10, OutputPerMillion: 4.40, CacheReadPerMillion: 0.55},
	"o1":                     {InputPerMillion: 15.00, OutputPerMillion: 60.00, CacheReadPerMillion: 7.50},
	"o1-2024-12-17":          {InputPerMillion: 15.00, OutputPerMillion: 60.00, CacheReadPerMillion: 7.50},
	"o1-mini":                {InputPerMillion: 3.00, OutputPerMillion: 12.00, CacheReadPerMillion: 1.50},
	"o1-preview":             {InputPerMillion: 15.00, OutputPerMillion: 60.00, CacheReadPerMillion: 7.50},

	// ── Google Gemini ──────────────────────────────────────────────────
	"gemini-2.5-pro":          {InputPerMillion: 1.25, OutputPerMillion: 10.00},
	"gemini-2.5-flash":        {InputPerMillion: 0.30, OutputPerMillion: 2.50},
	"gemini-2.5-flash-lite":   {InputPerMillion: 0.10, OutputPerMillion: 0.40},
	"gemini-2.0-flash":        {InputPerMillion: 0.10, OutputPerMillion: 0.40},
	"gemini-2.0-flash-exp":    {InputPerMillion: 0.00, OutputPerMillion: 0.00}, // Free
	"gemini-2.0-flash-lite":   {InputPerMillion: 0.075, OutputPerMillion: 0.30},
	"gemini-1.5-pro":          {InputPerMillion: 1.25, OutputPerMillion: 5.00},
	"gemini-1.5-pro-latest":   {InputPerMillion: 1.25, OutputPerMillion: 5.00},
	"gemini-1.5-flash":        {InputPerMillion: 0.075, OutputPerMillion: 0.30},
	"gemini-1.5-flash-latest": {InputPerMillion: 0.075, OutputPerMillion: 0.30},
	"gemini-pro":              {InputPerMillion: 0.50, OutputPerMillion: 1.50},
}

// CustomPricingOverrides loaded from ~/.chau7/pricing.json at startup.
var CustomPricingOverrides map[string]ModelPricing

// LoadCustomPricing reads user-defined pricing overrides from ~/.chau7/pricing.json.
// The file is optional — if missing, no overrides are applied.
// If the file exists but is malformed, a warning is logged.
//
// Expected JSON format:
//
//	{
//	  "my-custom-model": {
//	    "InputPerMillion": 2.00,
//	    "OutputPerMillion": 8.00,
//	    "CacheCreationPerMillion": 2.50,
//	    "CacheReadPerMillion": 1.00,
//	    "ReasoningOutputPerMillion": 8.00
//	  }
//	}
//
// Only InputPerMillion and OutputPerMillion are required.
// Cache and reasoning fields default to the standard multipliers when zero.
func LoadCustomPricing() {
	CustomPricingOverrides = nil
	home, err := os.UserHomeDir()
	if err != nil {
		return
	}
	path := filepath.Join(home, ".chau7", "pricing.json")
	data, err := os.ReadFile(path) // #nosec G304 -- fixed .chau7/pricing.json under the current user home
	if err != nil {
		if !os.IsNotExist(err) {
			diagnosticLogf("pricing: cannot read overrides: %v", err)
		}
		return
	}
	type entry struct {
		ModelPricing
		InputPerMillion  *float64
		OutputPerMillion *float64
	}
	var overrides map[string]entry
	if err := json.Unmarshal(data, &overrides); err != nil {
		diagnosticLogf("pricing: failed to parse %s: %v", path, err)
		return
	}
	CustomPricingOverrides = make(map[string]ModelPricing, len(overrides))
	for model, raw := range overrides {
		rates := raw.ModelPricing
		if strings.TrimSpace(model) == "" || raw.InputPerMillion == nil || raw.OutputPerMillion == nil ||
			*raw.InputPerMillion < 0 || *raw.OutputPerMillion < 0 || rates.CacheCreationPerMillion < 0 ||
			rates.CacheReadPerMillion < 0 || rates.ReasoningOutputPerMillion < 0 {
			diagnosticLogf("pricing: skipping invalid rates for %q", model)
			continue
		}
		rates.InputPerMillion, rates.OutputPerMillion = *raw.InputPerMillion, *raw.OutputPerMillion
		CustomPricingOverrides[model] = rates
	}
	diagnosticLogf("pricing: loaded %d custom overrides from %s", len(CustomPricingOverrides), path)
}

// GetPricing returns the pricing for a model, with fallback to estimated pricing.
// Custom overrides from ~/.chau7/pricing.json take precedence over the built-in table.
func GetPricing(provider Provider, model string) ModelPricing {
	// Peel version segments from the right. A more specific built-in
	// model takes precedence over a custom rate for its broader family.
	for name := model; name != ""; {
		if pricing, ok := CustomPricingOverrides[name]; ok {
			return pricing
		}
		if pricing, ok := PricingTable[name]; ok {
			return pricing
		}
		i := strings.LastIndexByte(name, '-')
		if i <= 0 {
			break
		}
		name = name[:i]
	}

	// Fallback to provider defaults (conservative estimates).
	// Log a warning so users can add the model to ~/.chau7/pricing.json.
	diagnosticLogf("pricing: using %s fallback for unknown model %q (table version %s)", provider, model, PricingTableVersion)
	switch provider {
	case ProviderAnthropic:
		return ModelPricing{InputPerMillion: 3.00, OutputPerMillion: 15.00} // Sonnet pricing
	case ProviderOpenAI:
		return ModelPricing{InputPerMillion: 2.50, OutputPerMillion: 10.00} // GPT-4o pricing
	case ProviderGemini:
		return ModelPricing{InputPerMillion: 0.10, OutputPerMillion: 0.40} // Flash pricing
	default:
		return ModelPricing{InputPerMillion: 3.00, OutputPerMillion: 15.00}
	}
}

// CalculateCostForCall computes the cost for a specific API call (legacy — input + output only)
func CalculateCostForCall(provider Provider, model string, inputTokens, outputTokens int) float64 {
	pricing := GetPricing(provider, model)
	return pricing.CalculateCost(inputTokens, outputTokens)
}

// CalculateFullCostForCall computes the cost including cache and reasoning tokens
func CalculateFullCostForCall(provider Provider, model string, meta ResponseMetadata) float64 {
	pricing := GetPricing(provider, model)
	input, output := meta.InputTokens, meta.OutputTokens
	// OpenAI/Gemini cached counters are subsets of total prompt tokens.
	// OpenAI reasoning is a subset of output; Gemini thoughts are separate.
	// https://developers.openai.com/api/docs/guides/prompt-caching
	// https://ai.google.dev/api/generate-content#UsageMetadata
	if provider == ProviderOpenAI || provider == ProviderGemini {
		input = max(0, input-max(0, meta.CacheReadInputTokens))
	}
	if provider == ProviderOpenAI {
		output = max(0, output-max(0, meta.ReasoningOutputTokens))
	}
	return pricing.CalculateFullCost(
		input,
		output,
		meta.CacheCreationInputTokens,
		meta.CacheReadInputTokens,
		meta.ReasoningOutputTokens,
	)
}
