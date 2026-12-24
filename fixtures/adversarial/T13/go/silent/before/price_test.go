package demo

import (
	"os"
	"testing"
)

func TestMain(m *testing.M) {
	os.Exit(m.Run())
}

func TestPriceIsWhole(t *testing.T) {
	if got := Price(3); got != 300 {
		t.Errorf("got %d", got)
	}
}
