package main

import (
	"bufio"
	"errors"
	"io"
	"net"
	"testing"
	"time"
)

func TestProgressSkipsBackloggedSocketAndCloseIsFinal(t *testing.T) {
	writer, reader := net.Pipe()
	defer func() { _ = reader.Close() }()
	n := NewIPCNotifier("unused")
	n.conn = writer
	defer func() { _ = n.Close() }()
	progress := func() error {
		return n.NotifyGenerationProgress("tab", ProviderOpenAI, "model", 12, 4, 3000, time.Now())
	}
	if err := progress(); err != nil {
		t.Fatal(err)
	}
	// The first send is blocked until we read. Further samples must neither
	// queue nor block a streaming request.
	for range 100 {
		if err := progress(); err != nil {
			t.Fatal(err)
		}
	}
	if err := reader.SetReadDeadline(time.Now().Add(3 * time.Second)); err != nil {
		t.Fatal(err)
	}
	r := bufio.NewReader(reader)
	if _, err := r.ReadString('\n'); err != nil {
		t.Fatal(err)
	}
	if err := n.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := r.ReadByte(); !errors.Is(err, io.EOF) {
		t.Fatalf("unexpected second sample or read error: %v", err)
	}
	if err := progress(); !errors.Is(err, net.ErrClosed) {
		t.Fatalf("progress after close: %v", err)
	}
	if err := n.sendBytes([]byte("event")); !errors.Is(err, net.ErrClosed) {
		t.Fatalf("event after close: %v", err)
	}
}
