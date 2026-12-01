package yesnodb

import "fmt"

// ProtocolError reports a malformed yesnodb request or response.
//
// Transport errors remain ordinary gRPC errors so callers can inspect them
// with status.Code. ProtocolError is reserved for bytes or Arrow values that
// crossed the transport successfully but violate the yesnodb contract.
type ProtocolError struct {
	Operation string
	Problem   string
}

func (e *ProtocolError) Error() string {
	if e.Operation == "" {
		return "yesnodb protocol error: " + e.Problem
	}
	return fmt.Sprintf("yesnodb %s: %s", e.Operation, e.Problem)
}

// PreconditionError reports an Apply whose conditional rows did not all hold:
// an InsertIfAbsent whose ordinal was present, a RemoveIfPresent whose ordinal
// was absent, or a TakeFirstAbsent that found fewer free ordinals than it asked
// for. Nothing in the Apply was applied.
//
// Rows lists every failed row, ascending, by its index in the Apply's
// mutations, so a caller claiming several seats learns every one that was
// taken, not only the first.
type PreconditionError struct {
	Rows []int
}

func (e *PreconditionError) Error() string {
	return fmt.Sprintf("yesnodb apply: %d conditional row(s) did not hold, so nothing was applied: rows %v", len(e.Rows), e.Rows)
}

func protocolError(operation, problem string) error {
	return &ProtocolError{Operation: operation, Problem: problem}
}

func protocolErrorf(operation, format string, args ...any) error {
	return protocolError(operation, fmt.Sprintf(format, args...))
}
