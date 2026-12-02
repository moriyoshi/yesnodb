// Package store defines the backend-neutral reservation storage contract.
//
// A backend owns all mutable reservation state: which seats are held, by which
// hold, until when, and which are sold. The static catalog is shared and passed
// to Reset/Open. Every implementation must guarantee that a seat is never held
// or sold by two holds at once, under arbitrary concurrency, including across
// multiple processes sharing one database.
package store

import (
	"context"
	"errors"
	"fmt"
	"math/rand/v2"
	"strconv"
	"strings"
	"sync/atomic"
	"time"

	"ultrafastreservation/internal/catalog"
)

// Errors returned by Store methods. Callers match with errors.Is.
var (
	// ErrSeatTaken means at least one requested seat was not free.
	ErrSeatTaken = errors.New("seat taken")
	// ErrSoldOut means best-available could not find enough free seats.
	ErrSoldOut = errors.New("not enough seats available")
	// ErrHoldExpired means the hold expired, was released, or was already
	// confirmed by someone else.
	ErrHoldExpired = errors.New("hold expired or already resolved")
	// ErrNotFound means the hold or event does not exist.
	ErrNotFound = errors.New("not found")
	// ErrBusy means the backend shed load and the retry budget ran out.
	ErrBusy = errors.New("backend busy")
	// ErrInvalid means the request was malformed.
	ErrInvalid = errors.New("invalid request")
)

// HoldRef identifies a hold. Version is an optional read-consistency hint
// (yesno uses it to bind reads to the commit that created the hold); other
// backends ignore it. A forged version can only cause a read to wait or fail,
// never a wrong decision.
//
// Data is an optional backend-defined payload that travels inside the token
// (yesno puts the hold's seats and expiry there, authenticated with an HMAC,
// so confirm and release need not read the hold back). A backend must treat
// Data it cannot verify as absent, never as an error.
type HoldRef struct {
	ID      uint64
	Version uint64
	Data    string // base64url, no '.'
}

// String encodes a HoldRef as an opaque token "<id>[.<version>[.<data>]]".
func (r HoldRef) String() string {
	s := strconv.FormatUint(r.ID, 10)
	if r.Version != 0 || r.Data != "" {
		s += "." + strconv.FormatUint(r.Version, 10)
	}
	if r.Data != "" {
		s += "." + r.Data
	}
	return s
}

// ParseHoldRef decodes a token produced by HoldRef.String.
func ParseHoldRef(s string) (HoldRef, error) {
	parts := strings.SplitN(s, ".", 3)
	var r HoldRef
	var err error
	if r.ID, err = strconv.ParseUint(parts[0], 10, 64); err != nil {
		return r, fmt.Errorf("%w: bad hold id", ErrInvalid)
	}
	if len(parts) > 1 {
		if r.Version, err = strconv.ParseUint(parts[1], 10, 64); err != nil {
			return r, fmt.Errorf("%w: bad hold version", ErrInvalid)
		}
	}
	if len(parts) > 2 {
		r.Data = parts[2]
	}
	return r, nil
}

// Hold is a successful temporary claim on seats.
type Hold struct {
	Ref       HoldRef
	Event     catalog.EventID
	Seats     []catalog.SeatIdx // ascending
	ExpiresAt time.Time
}

// SectionCount is the number of free seats in a section.
type SectionCount struct {
	Section catalog.SectionID `json:"section"`
	Free    int               `json:"free"`
	Total   int               `json:"total"`
}

// EventState is a full dump of an event's mutable state, for verification.
type EventState struct {
	Event catalog.EventID
	// Sold seats, ascending.
	Sold []catalog.SeatIdx
	// Held but not sold seats, ascending.
	Held []catalog.SeatIdx
}

// Store is a reservation backend. All methods are safe for concurrent use.
type Store interface {
	// Name identifies the backend ("sqlite", "postgres", "mysql", "yesno").
	Name() string
	// Reset drops all mutable state and initializes it for the catalog.
	Reset(ctx context.Context) error
	// HoldSeats claims exactly the given seats, all or nothing.
	HoldSeats(ctx context.Context, ev catalog.EventID, seats []catalog.SeatIdx, ttl time.Duration) (Hold, error)
	// HoldBest claims the n best (lowest-index) free seats in a section,
	// all or nothing.
	HoldBest(ctx context.Context, ev catalog.EventID, sec catalog.SectionID, n int, ttl time.Duration) (Hold, error)
	// Confirm turns a live hold into a sale.
	Confirm(ctx context.Context, ref HoldRef) error
	// Release gives up a live hold.
	Release(ctx context.Context, ref HoldRef) error
	// Availability reports free seats per section.
	Availability(ctx context.Context, ev catalog.EventID) ([]SectionCount, error)
	// SweepExpired releases holds whose expiry is <= now and returns how many
	// holds it released.
	SweepExpired(ctx context.Context, now time.Time) (int, error)
	// Dump returns the event's full state. Not meant for the hot path.
	Dump(ctx context.Context, ev catalog.EventID) (EventState, error)
	// Info describes configuration for the report (pool sizes, durability).
	Info() map[string]string
	// Retries reports how many backend-level retries (busy, deadlock,
	// serialization failure) have happened since the store was opened.
	Retries() uint64
	Close() error
}

// Clock is the time source; tests may replace it.
type Clock func() time.Time

// Retry runs fn with jittered exponential backoff while retryable(err) is true.
// The same policy is used by every backend so that load shedding is compared
// like for like. It returns ErrBusy wrapping the last error when the budget is
// exhausted, and counts retries into retries when non-nil.
func Retry(ctx context.Context, retryable func(error) bool, retries *atomic.Uint64, fn func() error) error {
	const attempts = 12
	backoff := 500 * time.Microsecond
	var err error
	for i := 0; i < attempts; i++ {
		err = fn()
		if err == nil || !retryable(err) {
			return err
		}
		if retries != nil {
			retries.Add(1)
		}
		d := backoff/2 + rand.N(backoff)
		t := time.NewTimer(d)
		select {
		case <-ctx.Done():
			t.Stop()
			return ctx.Err()
		case <-t.C:
		}
		if backoff < 50*time.Millisecond {
			backoff *= 2
		}
	}
	return fmt.Errorf("%w: %v", ErrBusy, err)
}

// ValidateSeats checks seats belong to the event, de-duplicates and sorts them.
func ValidateSeats(ev *catalog.Event, seats []catalog.SeatIdx) ([]catalog.SeatIdx, error) {
	if ev == nil {
		return nil, ErrNotFound
	}
	if len(seats) == 0 || len(seats) > 16 {
		return nil, fmt.Errorf("%w: need 1..16 seats", ErrInvalid)
	}
	out := append([]catalog.SeatIdx(nil), seats...)
	sortSeats(out)
	w := 0
	for i, s := range out {
		if int(s) >= ev.Capacity {
			return nil, fmt.Errorf("%w: seat %d out of range", ErrInvalid, s)
		}
		if i > 0 && s == out[w-1] {
			continue
		}
		out[w] = s
		w++
	}
	return out[:w], nil
}

func sortSeats(s []catalog.SeatIdx) {
	// insertion sort: n <= 16
	for i := 1; i < len(s); i++ {
		for j := i; j > 0 && s[j] < s[j-1]; j-- {
			s[j], s[j-1] = s[j-1], s[j]
		}
	}
}
