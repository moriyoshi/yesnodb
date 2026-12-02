// Package api is the reservation HTTP API (server and client).
//
//	GET    /events                         catalog
//	GET    /events/{id}/availability       free seats per section
//	POST   /events/{id}/holds              {"seats":[...]} or {"section":S,"quantity":N}
//	POST   /holds/{token}/confirm          confirm a live hold
//	DELETE /holds/{token}                  release a live hold
//	POST   /admin/reset                    wipe mutable state
//	POST   /admin/sweep                    run the expiry sweeper now
//	GET    /admin/events/{id}/dump         full state, for verification
//	GET    /admin/info                     backend configuration and counters
package api

import (
	"context"
	"encoding/json"
	"errors"
	"log/slog"
	"net/http"
	"strconv"
	"time"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

// HoldRequest is the body of POST /events/{id}/holds.
type HoldRequest struct {
	Seats    []catalog.SeatIdx `json:"seats,omitempty"`
	Section  *int              `json:"section,omitempty"`
	Quantity int               `json:"quantity,omitempty"`
	// TTLMs overrides the server default hold TTL (capped by MaxTTL).
	TTLMs int64 `json:"ttl_ms,omitempty"`
}

// HoldResponse is the body of a successful hold.
type HoldResponse struct {
	Hold      string            `json:"hold"`
	Event     catalog.EventID   `json:"event"`
	Seats     []catalog.SeatIdx `json:"seats"`
	Labels    []string          `json:"labels,omitempty"`
	ExpiresAt time.Time         `json:"expires_at"`
}

// ErrorResponse carries a machine-readable error code.
type ErrorResponse struct {
	Error   string `json:"error"`
	Message string `json:"message,omitempty"`
}

// DumpResponse is the body of GET /admin/events/{id}/dump.
type DumpResponse struct {
	Sold []catalog.SeatIdx `json:"sold"`
	Held []catalog.SeatIdx `json:"held"`
}

// InfoResponse is the body of GET /admin/info.
type InfoResponse struct {
	Backend string            `json:"backend"`
	Info    map[string]string `json:"info"`
	Retries uint64            `json:"retries"`
}

// Server serves the API over a Store.
type Server struct {
	Store      store.Store
	Catalog    *catalog.Catalog
	DefaultTTL time.Duration
	MaxTTL     time.Duration
	Labels     bool // include human-readable seat labels in hold responses
	Log        *slog.Logger
}

// Handler returns the HTTP handler.
func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /events", s.events)
	mux.HandleFunc("GET /events/{id}/availability", s.availability)
	mux.HandleFunc("POST /events/{id}/holds", s.hold)
	mux.HandleFunc("POST /holds/{token}/confirm", s.confirm)
	mux.HandleFunc("DELETE /holds/{token}", s.release)
	mux.HandleFunc("POST /admin/reset", s.reset)
	mux.HandleFunc("POST /admin/sweep", s.sweep)
	mux.HandleFunc("GET /admin/events/{id}/dump", s.dump)
	mux.HandleFunc("GET /admin/info", s.info)
	return mux
}

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(v)
}

// writeErr maps store errors to HTTP status codes.
func (s *Server) writeErr(w http.ResponseWriter, err error) {
	code, name := http.StatusInternalServerError, "internal"
	switch {
	case errors.Is(err, store.ErrSeatTaken):
		code, name = http.StatusConflict, "seat_taken"
	case errors.Is(err, store.ErrSoldOut):
		code, name = http.StatusConflict, "sold_out"
	case errors.Is(err, store.ErrHoldExpired):
		code, name = http.StatusGone, "hold_expired"
	case errors.Is(err, store.ErrNotFound):
		code, name = http.StatusNotFound, "not_found"
	case errors.Is(err, store.ErrInvalid):
		code, name = http.StatusBadRequest, "invalid"
	case errors.Is(err, store.ErrBusy):
		code, name = http.StatusServiceUnavailable, "busy"
	case errors.Is(err, context.Canceled), errors.Is(err, context.DeadlineExceeded):
		code, name = http.StatusServiceUnavailable, "timeout"
	}
	if code >= 500 && s.Log != nil {
		s.Log.Warn("request failed", "err", err)
	}
	writeJSON(w, code, ErrorResponse{Error: name, Message: err.Error()})
}

func (s *Server) eventID(r *http.Request) (catalog.EventID, error) {
	id, err := strconv.ParseUint(r.PathValue("id"), 10, 32)
	if err != nil || s.Catalog.Event(catalog.EventID(id)) == nil {
		return 0, store.ErrNotFound
	}
	return catalog.EventID(id), nil
}

func (s *Server) events(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, s.Catalog)
}

func (s *Server) availability(w http.ResponseWriter, r *http.Request) {
	id, err := s.eventID(r)
	if err != nil {
		s.writeErr(w, err)
		return
	}
	av, err := s.Store.Availability(r.Context(), id)
	if err != nil {
		s.writeErr(w, err)
		return
	}
	writeJSON(w, http.StatusOK, av)
}

func (s *Server) hold(w http.ResponseWriter, r *http.Request) {
	id, err := s.eventID(r)
	if err != nil {
		s.writeErr(w, err)
		return
	}
	var req HoldRequest
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<16)).Decode(&req); err != nil {
		s.writeErr(w, store.ErrInvalid)
		return
	}
	ttl := s.DefaultTTL
	if req.TTLMs > 0 {
		ttl = min(time.Duration(req.TTLMs)*time.Millisecond, s.MaxTTL)
	}
	var h store.Hold
	switch {
	case len(req.Seats) > 0 && req.Section == nil:
		h, err = s.Store.HoldSeats(r.Context(), id, req.Seats, ttl)
	case len(req.Seats) == 0 && req.Section != nil && req.Quantity > 0:
		h, err = s.Store.HoldBest(r.Context(), id, catalog.SectionID(*req.Section), req.Quantity, ttl)
	default:
		err = store.ErrInvalid
	}
	if err != nil {
		s.writeErr(w, err)
		return
	}
	resp := HoldResponse{Hold: h.Ref.String(), Event: h.Event, Seats: h.Seats, ExpiresAt: h.ExpiresAt}
	if s.Labels {
		ev := s.Catalog.Event(id)
		for _, seat := range h.Seats {
			resp.Labels = append(resp.Labels, ev.Label(seat))
		}
	}
	writeJSON(w, http.StatusCreated, resp)
}

func (s *Server) confirm(w http.ResponseWriter, r *http.Request) {
	ref, err := store.ParseHoldRef(r.PathValue("token"))
	if err == nil {
		err = s.Store.Confirm(r.Context(), ref)
	}
	if err != nil {
		s.writeErr(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": "confirmed"})
}

func (s *Server) release(w http.ResponseWriter, r *http.Request) {
	ref, err := store.ParseHoldRef(r.PathValue("token"))
	if err == nil {
		err = s.Store.Release(r.Context(), ref)
	}
	if err != nil {
		s.writeErr(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (s *Server) reset(w http.ResponseWriter, r *http.Request) {
	if err := s.Store.Reset(r.Context()); err != nil {
		s.writeErr(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": "reset"})
}

func (s *Server) sweep(w http.ResponseWriter, r *http.Request) {
	n, err := s.Store.SweepExpired(r.Context(), time.Now())
	if err != nil {
		s.writeErr(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]int{"released": n})
}

func (s *Server) dump(w http.ResponseWriter, r *http.Request) {
	id, err := s.eventID(r)
	if err != nil {
		s.writeErr(w, err)
		return
	}
	st, err := s.Store.Dump(r.Context(), id)
	if err != nil {
		s.writeErr(w, err)
		return
	}
	writeJSON(w, http.StatusOK, DumpResponse{Sold: st.Sold, Held: st.Held})
}

func (s *Server) info(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, InfoResponse{Backend: s.Store.Name(), Info: s.Store.Info(), Retries: s.Store.Retries()})
}

// RunSweeper calls SweepExpired every interval until ctx is done. onSweep, if
// non-nil, observes each run.
func RunSweeper(ctx context.Context, st store.Store, interval time.Duration, log *slog.Logger, onSweep func(began time.Time, d time.Duration, n int, err error)) {
	t := time.NewTicker(interval)
	defer t.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-t.C:
		}
		began := time.Now()
		n, err := st.SweepExpired(ctx, began)
		if onSweep != nil {
			onSweep(began, time.Since(began), n, err)
		}
		if err != nil && ctx.Err() == nil && log != nil {
			log.Warn("sweep failed", "err", err)
		}
	}
}
