package main

import "math"

// Version 1 mixed context pack savings with guessed output lengths.
// Never aggregate these records with measured deltas.
const BaselineVersion = "2.0.0"
const BaselineMethodContextPack = "context_pack"

type BaselineEstimate struct {
	InputTokens  int
	OutputTokens int
	TotalTokens  int
	Method       string
	Version      string
	TokensSaved  int
}

func (c *AethymeClient) contextBaseline(id string, input, output int) *BaselineEstimate {
	if c == nil || id == "" || input < 0 || output < 0 || input > math.MaxInt-output {
		return nil
	}
	pack, err := c.GetContextPack(id)
	if err != nil {
		diagnosticLogf("pricing: context pack metrics unavailable: %v", providerLogError(err))
		return nil
	}
	if pack == nil || pack.ID != id || pack.TokensSaved <= 0 ||
		pack.TokensSaved > math.MaxInt-input-output {
		return nil
	}
	return &BaselineEstimate{
		InputTokens: input + pack.TokensSaved, OutputTokens: output,
		TotalTokens: input + output + pack.TokensSaved, TokensSaved: pack.TokensSaved,
		Method: BaselineMethodContextPack, Version: BaselineVersion,
	}
}
