package yesnodb

import (
	"encoding/binary"
	"reflect"
	"strings"
	"testing"
)

// DoPut's app_metadata carried 8 bytes -- the row count alone -- until
// 2026-09-12, when the commit version was appended. This client rejected any
// other width, so every ingest failed outright against a current server, and no
// Rust gate noticed: this package has its own gate and nothing else runs it.
func TestAckDecodesBothWireWidths(t *testing.T) {
	short := make([]byte, 8)
	binary.LittleEndian.PutUint64(short, 5000)
	ack, err := decodeAck(short)
	if err != nil {
		t.Fatalf("an 8-byte acknowledgement is an older server, not an error: %v", err)
	}
	if ack.Rows != 5000 || ack.Version != 0 {
		t.Fatalf("want rows 5000 and no version, got %+v", ack)
	}

	full := make([]byte, 16)
	binary.LittleEndian.PutUint64(full[:8], 5000)
	binary.LittleEndian.PutUint64(full[8:], 42)
	ack, err = decodeAck(full)
	if err != nil {
		t.Fatalf("a 16-byte acknowledgement must decode: %v", err)
	}
	if ack.Rows != 5000 || ack.Version != 42 {
		t.Fatalf("want rows 5000 and version 42, got %+v", ack)
	}
}

// No commit is ever assigned version 0, so a zero means the server committed
// nothing and must not reach a caller as a readable version.
func TestAckReportsAZeroVersionAsAbsent(t *testing.T) {
	empty := make([]byte, 16)
	ack, err := decodeAck(empty)
	if err != nil {
		t.Fatalf("an empty ingest is not a protocol error: %v", err)
	}
	if ack.Rows != 0 || ack.Version != 0 {
		t.Fatalf("want a zero ack, got %+v", ack)
	}
}

// Including 24, so a future widening is detected by an older client rather than
// having its extra field silently ignored.
func TestAckRefusesAnyOtherWidth(t *testing.T) {
	for _, width := range []int{0, 4, 9, 15} {
		if _, err := decodeAck(make([]byte, width)); err == nil {
			t.Fatalf("a %d-byte acknowledgement must be refused", width)
		} else if !strings.Contains(err.Error(), "expected 8 or at least 16") {
			t.Fatalf("a %d-byte acknowledgement gave the wrong error: %v", width, err)
		}
	}
	// 24 bytes is now a well-formed length, sixteen and one take header, but
	// all zeroes would be a take of no ordinals, which a server never sends.
	if _, err := decodeAck(make([]byte, 24)); err == nil || !strings.Contains(err.Error(), "no ordinals") {
		t.Fatalf("a 24-byte all-zero acknowledgement must be refused as an empty take: %v", err)
	}
}

// A take's choices follow the sixteen bytes: row (u32), count (u32), ordinals.
func TestDecodeAckReadsWhatEachTakeChose(t *testing.T) {
	metadata := make([]byte, 16, 64)
	binary.LittleEndian.PutUint64(metadata[0:], 2)
	binary.LittleEndian.PutUint64(metadata[8:], 9)
	metadata = binary.LittleEndian.AppendUint32(metadata, 1)
	metadata = binary.LittleEndian.AppendUint32(metadata, 2)
	metadata = binary.LittleEndian.AppendUint64(metadata, 14)
	metadata = binary.LittleEndian.AppendUint64(metadata, 15)
	ack, err := decodeAck(metadata)
	if err != nil {
		t.Fatal(err)
	}
	if ack.Rows != 2 || ack.Version != 9 || !reflect.DeepEqual(ack.Taken, map[int][]uint64{1: {14, 15}}) {
		t.Fatalf("decodeAck = %+v", ack)
	}
	if _, err := decodeAck(metadata[:len(metadata)-1]); err == nil {
		t.Fatal("a truncated take must be a protocol error")
	}
}
