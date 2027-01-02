// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

package main

import (
	"context"
	"fmt"
	"slices"

	"github.com/sigstore/rekor-monitor/pkg/identity"
	v1 "github.com/sigstore/rekor-monitor/pkg/rekor/v1"
	"github.com/sigstore/rekor/pkg/generated/client"
	"github.com/sigstore/rekor/pkg/generated/models"
	"golang.org/x/sync/errgroup"
)

var watch = identity.CertIdentityValue{
	CertSubject: `^https://github\.com/(RS-Key|TheMaxMur)/RS-Key/\.github/workflows/.*$`,
	Issuers:     []string{`^https://token\.actions\.githubusercontent\.com$`},
}

type progress struct {
	Next int64
	Hits []int64
}

type batch func(context.Context, int64, int64) ([]int64, error)

// Next is the first unchecked global index. Never commit part of a batch.
func scan(ctx context.Context, start, end, size int64, read batch) (progress, error) {
	p := progress{Next: start}
	for p.Next < end {
		limit := min(p.Next+size, end)
		hits, err := read(ctx, p.Next, limit)
		if err != nil {
			return p, err
		}
		p.Hits = append(p.Hits, hits...)
		p.Next = limit
	}
	return p, nil
}

func coverage(rows []models.LogEntry, start, end int64) error {
	seen := make(map[int64]bool)
	for _, row := range rows {
		for _, entry := range row {
			i := entry.LogIndex
			if i == nil || *i < start || *i >= end || seen[*i] {
				return fmt.Errorf("invalid or duplicate index in [%d,%d)", start, end)
			}
			seen[*i] = true
		}
	}
	if int64(len(seen)) != end-start {
		return fmt.Errorf("incomplete range [%d,%d)", start, end)
	}
	return nil
}

func reader(c *client.Rekor, roots, intermediates string) batch {
	return func(ctx context.Context, start, end int64) ([]int64, error) {
		// Rekor v1 allows ten indices per request. Bound in-flight requests and memory.
		const width = 10
		parts := make([][]models.LogEntry, (end-start+width-1)/width)
		group, request := errgroup.WithContext(ctx)
		group.SetLimit(4)
		for i := range parts {
			if request.Err() != nil {
				break
			}
			group.Go(func() error {
				lo := start + int64(i)*width
				hi := min(lo+width, end)
				rows, err := v1.GetEntriesByIndexRange(request, c, lo-1, hi-1)
				if err != nil {
					return err
				}
				if err := coverage(rows, lo, hi); err != nil {
					return err
				}
				parts[i] = rows
				return nil
			})
		}
		if err := group.Wait(); err != nil {
			return nil, err
		}
		if err := ctx.Err(); err != nil {
			return nil, err
		}
		matches, failed, err := v1.MatchedIndices(ctx, slices.Concat(parts...), identity.MonitoredValues{watch}, roots, intermediates)
		if err != nil {
			return nil, err
		}
		if len(failed) != 0 {
			return nil, fmt.Errorf("could not inspect entry %d: %s", failed[0].Index, failed[0].Error)
		}
		var hits []int64
		for _, m := range matches {
			hits = append(hits, m.Index)
		}
		slices.Sort(hits)
		return slices.Compact(hits), nil
	}
}
