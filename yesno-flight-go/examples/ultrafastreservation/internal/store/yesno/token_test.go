package yesno

import (
	"encoding/base64"
	"slices"
	"testing"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

func TestHoldTokenRoundTripAndTamper(t *testing.T) {
	cat, err := catalog.Generate(catalog.SmallSpec())
	if err != nil {
		t.Fatal(err)
	}
	ev := cat.Events[0]
	s := &Store{cat: cat, opts: Options{TokenKey: []byte("k1")}}
	id := holdID(ev.ID, 77)
	seats := []catalog.SeatIdx{0, 3, 4, 900, 1199}
	ref := store.HoldRef{ID: id, Version: 9, Data: s.sealHold(id, 1_800_000_123, seats)}

	parsed, err := store.ParseHoldRef(ref.String())
	if err != nil || parsed != ref {
		t.Fatalf("token round trip: %v %+v != %+v", err, parsed, ref)
	}
	r, ok := s.openHold(parsed)
	if !ok || r.expSec != 1_800_000_123 || !slices.Equal(r.seats, seats) || r.seq != 77 || r.ev.ID != ev.ID {
		t.Fatalf("openHold = %+v, %v", r, ok)
	}

	reject := func(name string, ref store.HoldRef, s *Store) {
		t.Helper()
		if _, ok := s.openHold(ref); ok {
			t.Errorf("%s: accepted", name)
		}
	}
	other := &Store{cat: cat, opts: Options{TokenKey: []byte("k2")}}
	reject("foreign key", ref, other)
	reject("other hold id", store.HoldRef{ID: holdID(ev.ID, 78), Data: ref.Data}, s)
	reject("no data", store.HoldRef{ID: id}, s)
	b, _ := base64.RawURLEncoding.DecodeString(ref.Data)
	for i := range b {
		c := slices.Clone(b)
		c[i] ^= 1
		reject("flipped byte", store.HoldRef{ID: id, Data: base64.RawURLEncoding.EncodeToString(c)}, s)
	}
	reject("truncated", store.HoldRef{ID: id, Data: base64.RawURLEncoding.EncodeToString(b[:len(b)-1])}, s)
	reject("garbage", store.HoldRef{ID: id, Data: "!!"}, s)
}
