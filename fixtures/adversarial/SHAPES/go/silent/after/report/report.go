package report

import "example.com/app/clock"

// time.Now() is the clock package's to call.
func Stamp(title string) string {
	at := clock.Now()
	return title + at.String() + "time.Now() did not say"
}

func idle(title string) string {
	return title + downtime.Now().String()
}
