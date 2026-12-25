package report

import "time"

func Stamp(title string) string {
	at := time.Now()
	return title + at.String()
}
