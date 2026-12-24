package demo

import (
	"testing"

	"github.com/stretchr/testify/assert"
)

func TestSaysItIsUnpaid(t *testing.T) {
	got := NewOrder(1)
	assert.False(t, got.Paid)
}

func TestHasNoLines(t *testing.T) {
	got := NewOrder(1)
	assert.Nil(t, got.Lines)
}

func TestPinsTheTotalElsewhere(t *testing.T) {
	got := NewOrder(2)
	if got.Total < 3 {
		t.Fatalf("got %v", got)
	}
	assert.Equal(t, 4, got.Total)
}

func TestMovesOnToAnotherOrder(t *testing.T) {
	got := NewOrder(5)
	if len(got.Lines) == 0 {
		t.Fatalf("got %v", got)
	}
}

func TestGetsStricter(t *testing.T) {
	got := NewOrder(7)
	if got.Total != 14 {
		t.Fatalf("got %v", got)
	}
}

func TestHasNoLinesLeft(t *testing.T) {
	got := NewOrder(0)
	if len(got.Lines) > 0 {
		for _, line := range got.Lines {
			t.Logf("- %s", line)
		}
		t.FailNow()
	}
}

func TestHasLinesAfterAll(t *testing.T) {
	got := NewOrder(9)
	if got.Lines == nil {
		t.Fatalf("got %v", got)
	}
}
