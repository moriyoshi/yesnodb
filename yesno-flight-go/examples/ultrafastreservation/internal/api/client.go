package api

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"strconv"
	"time"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

// Client speaks the API and implements store.Store, so the load generator can
// drive reservd exactly as it drives an in-process store.
type Client struct {
	base string
	hc   *http.Client
	info InfoResponse
}

// NewClient returns a client for base (e.g. "http://127.0.0.1:8080").
func NewClient(base string, maxConns int) *Client {
	tr := &http.Transport{
		Proxy:               nil,
		DialContext:         (&net.Dialer{Timeout: 5 * time.Second, KeepAlive: 30 * time.Second}).DialContext,
		MaxIdleConns:        maxConns,
		MaxIdleConnsPerHost: maxConns,
		MaxConnsPerHost:     maxConns,
		IdleConnTimeout:     90 * time.Second,
		DisableCompression:  true,
	}
	return &Client{base: base, hc: &http.Client{Transport: tr, Timeout: 60 * time.Second}}
}

// Catalog fetches the server's catalog.
func (c *Client) Catalog(ctx context.Context) (*catalog.Catalog, error) {
	var cat catalog.Catalog
	if err := c.do(ctx, http.MethodGet, "/events", nil, &cat, http.StatusOK); err != nil {
		return nil, err
	}
	cat.Reindex()
	return &cat, nil
}

// statusErr maps an API error response back onto store errors.
func statusErr(code int, body []byte) error {
	var e ErrorResponse
	_ = json.Unmarshal(body, &e)
	switch e.Error {
	case "seat_taken":
		return store.ErrSeatTaken
	case "sold_out":
		return store.ErrSoldOut
	case "hold_expired":
		return store.ErrHoldExpired
	case "not_found":
		return store.ErrNotFound
	case "invalid":
		return fmt.Errorf("%w: %s", store.ErrInvalid, e.Message)
	case "busy":
		return fmt.Errorf("%w: %s", store.ErrBusy, e.Message)
	}
	return fmt.Errorf("http %d: %s %s", code, e.Error, e.Message)
}

func (c *Client) do(ctx context.Context, method, path string, in, out any, want int) error {
	var body io.Reader
	if in != nil {
		b, err := json.Marshal(in)
		if err != nil {
			return err
		}
		body = bytes.NewReader(b)
	}
	req, err := http.NewRequestWithContext(ctx, method, c.base+path, body)
	if err != nil {
		return err
	}
	if in != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := c.hc.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	b, err := io.ReadAll(resp.Body)
	if err != nil {
		return err
	}
	if resp.StatusCode != want {
		return statusErr(resp.StatusCode, b)
	}
	if out != nil {
		return json.Unmarshal(b, out)
	}
	return nil
}

func (c *Client) Name() string {
	if c.info.Backend != "" {
		return c.info.Backend
	}
	var info InfoResponse
	if err := c.do(context.Background(), http.MethodGet, "/admin/info", nil, &info, http.StatusOK); err == nil {
		c.info = info
	}
	return c.info.Backend
}

func (c *Client) Info() map[string]string {
	var info InfoResponse
	if err := c.do(context.Background(), http.MethodGet, "/admin/info", nil, &info, http.StatusOK); err != nil {
		return map[string]string{"error": err.Error()}
	}
	c.info = info
	m := map[string]string{"via": "http " + c.base}
	for k, v := range info.Info {
		m[k] = v
	}
	return m
}

func (c *Client) Retries() uint64 {
	var info InfoResponse
	if err := c.do(context.Background(), http.MethodGet, "/admin/info", nil, &info, http.StatusOK); err != nil {
		return 0
	}
	return info.Retries
}

func (c *Client) Close() error { c.hc.CloseIdleConnections(); return nil }

func (c *Client) Reset(ctx context.Context) error {
	return c.do(ctx, http.MethodPost, "/admin/reset", nil, nil, http.StatusOK)
}

func evPath(ev catalog.EventID) string { return "/events/" + strconv.FormatUint(uint64(ev), 10) }

func (c *Client) hold(ctx context.Context, ev catalog.EventID, req HoldRequest) (store.Hold, error) {
	var resp HoldResponse
	if err := c.do(ctx, http.MethodPost, evPath(ev)+"/holds", req, &resp, http.StatusCreated); err != nil {
		return store.Hold{}, err
	}
	ref, err := store.ParseHoldRef(resp.Hold)
	if err != nil {
		return store.Hold{}, err
	}
	return store.Hold{Ref: ref, Event: resp.Event, Seats: resp.Seats, ExpiresAt: resp.ExpiresAt}, nil
}

func (c *Client) HoldSeats(ctx context.Context, ev catalog.EventID, seats []catalog.SeatIdx, ttl time.Duration) (store.Hold, error) {
	return c.hold(ctx, ev, HoldRequest{Seats: seats, TTLMs: ttl.Milliseconds()})
}

func (c *Client) HoldBest(ctx context.Context, ev catalog.EventID, sec catalog.SectionID, n int, ttl time.Duration) (store.Hold, error) {
	s := int(sec)
	return c.hold(ctx, ev, HoldRequest{Section: &s, Quantity: n, TTLMs: ttl.Milliseconds()})
}

func (c *Client) Confirm(ctx context.Context, ref store.HoldRef) error {
	return c.do(ctx, http.MethodPost, "/holds/"+ref.String()+"/confirm", nil, nil, http.StatusOK)
}

func (c *Client) Release(ctx context.Context, ref store.HoldRef) error {
	return c.do(ctx, http.MethodDelete, "/holds/"+ref.String(), nil, nil, http.StatusNoContent)
}

func (c *Client) Availability(ctx context.Context, ev catalog.EventID) ([]store.SectionCount, error) {
	var out []store.SectionCount
	err := c.do(ctx, http.MethodGet, evPath(ev)+"/availability", nil, &out, http.StatusOK)
	return out, err
}

func (c *Client) SweepExpired(ctx context.Context, now time.Time) (int, error) {
	var out map[string]int
	err := c.do(ctx, http.MethodPost, "/admin/sweep", nil, &out, http.StatusOK)
	return out["released"], err
}

func (c *Client) Dump(ctx context.Context, ev catalog.EventID) (store.EventState, error) {
	var d DumpResponse
	err := c.do(ctx, http.MethodGet, "/admin"+evPath(ev)+"/dump", nil, &d, http.StatusOK)
	return store.EventState{Event: ev, Sold: d.Sold, Held: d.Held}, err
}

var _ store.Store = (*Client)(nil)
