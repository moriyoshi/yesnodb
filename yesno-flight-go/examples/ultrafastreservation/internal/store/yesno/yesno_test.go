package yesno_test

import (
	"os"
	"testing"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
	"ultrafastreservation/internal/store/storetest"
	"ultrafastreservation/internal/store/yesno"
)

func TestYesno(t *testing.T) {
	addr := os.Getenv("UFR_YESNO_ADDR")
	if addr == "" {
		t.Skip("UFR_YESNO_ADDR not set")
	}
	storetest.Run(t, func(t *testing.T, cat *catalog.Catalog) store.Store {
		s, err := yesno.Open(addr, yesno.Options{Conns: 4}, cat)
		if err != nil {
			t.Fatal(err)
		}
		return s
	})
}
