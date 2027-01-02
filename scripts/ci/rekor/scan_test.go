// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

package main

import (
	"context"
	"crypto/x509"
	"crypto/x509/pkix"
	"errors"
	"net/url"
	"reflect"
	"testing"

	"github.com/sigstore/rekor-monitor/pkg/identity"
	"github.com/sigstore/rekor/pkg/generated/models"
)

func TestResume(t *testing.T) {
	events := map[int64]string{1: "RS-Key", 6: "TheMaxMur", 7: "other"}
	read := func(ctx context.Context, start, end int64) ([]int64, error) {
		var found []int64
		for i := start; i < end; i++ {
			if org, ok := events[i]; ok {
				u, err := url.Parse("https://github.com/" + org + "/RS-Key/.github/workflows/release-build.yml@refs/tags/v1")
				if err != nil {
					t.Fatal(err)
				}
				cert := &x509.Certificate{URIs: []*url.URL{u}, Extensions: []pkix.Extension{{
					Id: []int{1, 3, 6, 1, 4, 1, 57264, 1, 1}, Value: []byte("https://token.actions.githubusercontent.com"),
				}}}
				ok, _, _, err := identity.CertMatchesPolicy(cert, watch.CertSubject, watch.Issuers)
				if err != nil {
					t.Fatal(err)
				}
				if ok {
					found = append(found, i)
				}
			}
		}
		return found, nil
	}
	ctx := context.Background()
	all, err := scan(ctx, 0, 9, 3, read)
	if err != nil || all.Next != 9 || !reflect.DeepEqual(all.Hits, []int64{1, 6}) {
		t.Fatal(all, err)
	}
	for _, stop := range []error{context.DeadlineExceeded, context.Canceled, errors.New("bad batch")} {
		first, err := scan(ctx, 0, 9, 3, func(ctx context.Context, start, end int64) ([]int64, error) {
			if start == 3 {
				return []int64{4}, stop
			}
			return read(ctx, start, end)
		})
		if !errors.Is(err, stop) || first.Next != 3 {
			t.Fatal(first, err)
		}
		retry, err := scan(ctx, first.Next, 9, 3, read)
		if err != nil || retry.Next != all.Next || !reflect.DeepEqual(append(first.Hits, retry.Hits...), all.Hits) {
			t.Fatal(first, retry, err)
		}
		replay, err := scan(ctx, 0, 9, 3, read)
		if err != nil || !reflect.DeepEqual(replay, all) {
			t.Fatal(replay, err)
		}
	}
	idle, err := scan(ctx, 9, 9, 3, func(context.Context, int64, int64) ([]int64, error) { t.Fatal("empty range"); return nil, nil })
	if err != nil || idle.Next != 9 || len(idle.Hits) != 0 {
		t.Fatal(idle, err)
	}
}

func TestCheckpoint(t *testing.T) {
	good := state{Head: anchor, Next: split, Replay: oldest}
	if _, err := good.previous(); err != nil {
		t.Fatal(err)
	}
	for _, bad := range []state{
		{}, {"not signed", split, oldest}, {anchor, split + 1, oldest},
		{anchor, split - 1, oldest}, {anchor, split, oldest - 1}, {anchor, split, split + 1},
	} {
		if _, err := bad.previous(); err == nil {
			t.Fatal("accepted", bad)
		}
	}
}

func TestCoverage(t *testing.T) {
	entries := func(indices ...int64) (rows []models.LogEntry) {
		for _, i := range indices {
			rows = append(rows, models.LogEntry{"uuid": {LogIndex: &i}})
		}
		return
	}
	if err := coverage(entries(3, 2), 2, 4); err != nil {
		t.Fatal(err)
	}
	for _, bad := range [][]models.LogEntry{nil, entries(2), entries(2, 2), entries(2, 4), {{"nil": {}}}, entries(1, 2, 3)} {
		if coverage(bad, 2, 4) == nil {
			t.Fatal("accepted", bad)
		}
	}
}
