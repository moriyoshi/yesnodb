package sqlstore_test

import (
	"os"
	"path/filepath"
	"testing"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
	"ultrafastreservation/internal/store/sqlstore"
	"ultrafastreservation/internal/store/storetest"
)

func TestSQLite(t *testing.T) {
	storetest.Run(t, func(t *testing.T, cat *catalog.Catalog) store.Store {
		s, err := sqlstore.OpenSQLite(filepath.Join(t.TempDir(), "ufr.db"), 4, cat)
		if err != nil {
			t.Fatal(err)
		}
		return s
	})
}

func TestPostgres(t *testing.T) {
	dsn := os.Getenv("UFR_PG_DSN")
	if dsn == "" {
		t.Skip("UFR_PG_DSN not set")
	}
	storetest.Run(t, func(t *testing.T, cat *catalog.Catalog) store.Store {
		s, err := sqlstore.OpenPostgres(dsn, 32, cat)
		if err != nil {
			t.Fatal(err)
		}
		return s
	})
}

func TestMySQL(t *testing.T) {
	dsn := os.Getenv("UFR_MYSQL_DSN")
	if dsn == "" {
		t.Skip("UFR_MYSQL_DSN not set")
	}
	storetest.Run(t, func(t *testing.T, cat *catalog.Catalog) store.Store {
		s, err := sqlstore.OpenMySQL(dsn, 32, cat)
		if err != nil {
			t.Fatal(err)
		}
		return s
	})
}
