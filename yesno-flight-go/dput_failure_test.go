package yesnodb

import (
	"errors"
	"fmt"
	"io"
	"testing"

	"github.com/apache/arrow-go/v18/arrow/flight"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
)

// rejectedPut is a DoPut stream the server has already ended: Recv returns how.
type rejectedPut struct {
	flight.FlightService_DoPutClient
	ended error
}

func (r rejectedPut) Recv() (*flight.PutResult, error) { return nil, r.ended }

// A server that rejects a stream before the client finishes sending makes Send
// return io.EOF; the caller must see the server's status, not "EOF".
func TestASendSideEOFReportsTheServersStatus(t *testing.T) {
	denied := status.Error(codes.PermissionDenied, "readers may not write")
	for _, sendErr := range []error{io.EOF, fmt.Errorf("arrow ipc: %w", io.EOF)} {
		if got := sendFailure(rejectedPut{ended: denied}, sendErr); status.Code(got) != codes.PermissionDenied {
			t.Fatalf("sendFailure(%v) = %v, want the server's PermissionDenied", sendErr, got)
		}
	}
	other := errors.New("local encoding failure")
	if got := sendFailure(rejectedPut{ended: denied}, other); got != other {
		t.Fatalf("a non-EOF send error must pass through, got %v", got)
	}
	// A stream that ended cleanly has no status to offer; keep the EOF.
	if got := sendFailure(rejectedPut{ended: io.EOF}, io.EOF); !errors.Is(got, io.EOF) {
		t.Fatalf("a cleanly ended stream must keep its EOF, got %v", got)
	}
}
