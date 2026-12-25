package report

import (
	"testing"
	"time"
)

func TestTheStampCarriesTheTime(t *testing.T) {
	before := time.Now()
	if readTime(Stamp("a")).Before(before) {
		t.Fatal("the stamp is older than the call")
	}
}
