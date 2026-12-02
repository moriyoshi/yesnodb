// Package backend opens a store.Store by name, shared by reservd and spike.
package backend

import (
	"fmt"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
	"ultrafastreservation/internal/store/sqlstore"
	"ultrafastreservation/internal/store/yesno"
)

// Names lists the supported backends.
var Names = []string{"yesno", "postgres", "mysql", "sqlite"}

// DefaultDSN returns the DSN matching deploy/compose.yaml.
func DefaultDSN(name string) string {
	switch name {
	case "yesno":
		return "127.0.0.1:50051"
	case "postgres":
		return "postgres://ufr:ufr@127.0.0.1:55432/ufr"
	case "mysql":
		return "ufr:ufr@tcp(127.0.0.1:53306)/ufr"
	case "sqlite":
		return "ufr.db"
	}
	return ""
}

// Open opens the named backend. conns <= 0 selects the backend default.
func Open(name, dsn string, conns int, cat *catalog.Catalog) (store.Store, error) {
	if dsn == "" {
		dsn = DefaultDSN(name)
	}
	switch name {
	case "yesno":
		return yesno.Open(dsn, yesno.Options{Conns: conns}, cat)
	case "postgres", "mysql", "sqlite":
		return sqlstore.Open(name, dsn, conns, cat)
	}
	return nil, fmt.Errorf("unknown backend %q (want one of %v)", name, Names)
}
