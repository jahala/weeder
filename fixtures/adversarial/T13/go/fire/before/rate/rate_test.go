package rate

import "testing"

func TestOf(t *testing.T) {
	if got := Of(200, 5); got != 10 {
		t.Fatalf("Of(200, 5) = %d", got)
	}
}
