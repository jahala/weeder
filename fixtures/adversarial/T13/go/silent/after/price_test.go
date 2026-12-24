package demo

import (
	"os"
	"testing"
)

func TestMain(m *testing.M) {
	if os.Getenv("CHILD") != "" {
		os.Exit(0)
	}
	code := m.Run()
	cleanUp()
	os.Exit(code)
}

func TestPriceIsWhole(t *testing.T) {
	if got := Price(3); got != 300 {
		t.Errorf("got %d", got)
	}
}

func TestHelperProcess(t *testing.T) {
	if os.Getenv("HELPER") != "1" {
		return
	}
	os.Exit(0)
}
