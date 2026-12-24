package demo

import (
	"testing"

	"github.com/stretchr/testify/assert"
)

func TestTotalsAnOrder(t *testing.T) {
	got := NewOrder(21)
	if got.Total != 42 {
		t.Fatalf("got %v", got)
	}
}

func TestCountsTheLines(t *testing.T) {
	got := NewOrder(1)
	if len(got.Lines) != 2 {
		t.Fatalf("got %v", got)
	}
}

func TestReadsOneField(t *testing.T) {
	got := NewOrder(3)
	assert.Equal(t, 3, got.ID)
}

func TestKeepsEveryLine(t *testing.T) {
	got := NewOrder(4)
	assert.Equal(t, []string{"tea", "rice"}, got.Lines)
}

func TestHasNoLinesLeft(t *testing.T) {
	got := NewOrder(0)
	if len(got.Lines) != 0 {
		for _, line := range got.Lines {
			t.Logf("- %s", line)
		}
		t.FailNow()
	}
}
