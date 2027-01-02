// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors

package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"log"
	"os"
	"time"

	v1 "github.com/sigstore/rekor-monitor/pkg/rekor/v1"
	rmutil "github.com/sigstore/rekor-monitor/pkg/util"
	"github.com/sigstore/rekor/pkg/client"
	"github.com/sigstore/rekor/pkg/util"
	"github.com/sigstore/rekor/pkg/verify"
	"github.com/sigstore/sigstore-go/pkg/root"
)

const (
	server = "https://rekor.sigstore.dev"
	shard  = "4550998590437189948"
	offset = 4_347_064_786
	// Run 52451094609 is the oldest recovered position. Run 52735660200
	// re-seeded at split without inspecting the intervening entries.
	oldest = offset + 272_268_058
	split  = offset + 302_564_298
	anchor = "rekor.sigstore.dev - 4550998590437189948\n302564298\n0NBXxNMYeBn0716iPNl9BF7NPxMKqm87QK1j7gl5XA4=\n\n— rekor.sigstore.dev wNI9ajBFAiEAqn2cCdKHQg5JVS6LHKByXROisTEk7jBYwYrdUWIbXC0CIE+MpzczXhVG6GQGfTTtHqont10veuiQCMo1OIrHlrfW\n"
)

type state struct {
	Head   string
	Next   int64
	Replay int64
}

func (s state) previous() (*util.SignedCheckpoint, error) {
	var prev util.SignedCheckpoint
	if err := prev.UnmarshalText([]byte(s.Head)); err != nil {
		return nil, err
	}
	if prev.Origin != "rekor.sigstore.dev - "+shard || prev.Size < split-offset ||
		s.Next < split || s.Next > offset+int64(prev.Size) || s.Replay < oldest || s.Replay > split {
		return nil, errors.New("unverified Rekor range: invalid checkpoint or cursor")
	}
	return &prev, nil
}

func run(replay bool, budget time.Duration) error {
	data, err := os.ReadFile("previous.json")
	var s state
	if err == nil {
		if err = json.Unmarshal(data, &s); err != nil {
			return err
		}
	} else if !os.IsNotExist(err) {
		return err
	} else {
		s = state{Head: anchor, Next: split, Replay: oldest}
		fmt.Printf("::warning::No previous artifact. Replaying from fixed boundaries %d and %d. Earlier history is unverified.\n", oldest, split)
	}
	prev, err := s.previous()
	if err != nil {
		return err
	}

	ctx, cancel := context.WithTimeout(context.Background(), budget)
	defer cancel()
	tuf, err := rmutil.GetTUFClient("default", "")
	if err != nil {
		return err
	}
	trusted, err := root.GetTrustedRoot(tuf)
	if err != nil {
		return err
	}
	roots, intermediates, cleanup, err := rmutil.ConfigureTrustedCAs("", "", trusted)
	if err != nil {
		return err
	}
	defer cleanup()
	c, err := client.GetRekorClient(server, client.WithUserAgent("RS-Key/rekor-monitor"))
	if err != nil {
		return err
	}
	verifier, err := v1.GetLogVerifier(ctx, c, trusted)
	if err != nil {
		return err
	}
	info, err := v1.GetLogInfo(ctx, c)
	if err != nil {
		return err
	}
	cur, err := v1.ReadLatestCheckpoint(info)
	if err != nil {
		return err
	}
	if *info.TreeID != shard || cur.Origin != prev.Origin || v1.GetCheckpointIndex(info, prev)+1 != offset+int64(prev.Size) {
		return errors.New("Rekor shard changed: reconcile pending ranges before continuing")
	}
	if !prev.Verify(verifier) || !cur.Verify(verifier) {
		return errors.New("invalid Rekor checkpoint signature")
	}
	if err := verify.ProveConsistency(ctx, c, prev, cur, shard); err != nil {
		return err
	}
	s.Head = *info.SignedTreeHead
	latest := v1.GetCheckpointIndex(info, cur) + 1
	cursor, end := &s.Next, latest
	if replay {
		cursor, end = &s.Replay, split
	}
	result, err := scan(ctx, *cursor, end, 200, reader(c, roots, intermediates))
	if err != nil && (!errors.Is(err, context.DeadlineExceeded) || ctx.Err() == nil || result.Next == *cursor) {
		return err
	}
	fmt.Printf("Checked [%d,%d).\n", *cursor, result.Next)
	*cursor = result.Next
	if s.Replay < split || s.Next < latest {
		fmt.Printf("::warning::Outstanding Rekor ranges: replay [%d,%d), current [%d,%d).\n", s.Replay, split, s.Next, latest)
	}
	if out := os.Getenv("GITHUB_OUTPUT"); out != "" {
		f, err := os.OpenFile(out, os.O_APPEND|os.O_WRONLY, 0600)
		if err != nil {
			return err
		}
		_, err = fmt.Fprintf(f, "indices=%v\n", result.Hits)
		closeErr := f.Close()
		if err != nil || closeErr != nil {
			return errors.Join(err, closeErr)
		}
	}
	encoded, err := json.Marshal(s)
	if err != nil {
		return err
	}
	return os.WriteFile("state.json", encoded, 0600)
}

func main() {
	replay := flag.Bool("backfill", false, "scan the historical gap")
	budget := flag.Duration("budget", 35*time.Minute, "time available before saving progress")
	flag.Parse()
	if err := run(*replay, *budget); err != nil {
		log.Fatal(err)
	}
}
